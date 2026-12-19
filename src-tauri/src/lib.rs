mod agents;
mod config;
mod focus;
mod mcping;
mod media;
mod orca;
mod panel;
mod placement;
mod system;
mod t3;

use agents::{Agent, Chip, ChipState, Notice, Source};
use config::{Config, Show};
use mcping::ScreenStatus;
use panel::PanelKind;
use serde::Serialize;
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use system::SystemStats;
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};
use tauri_plugin_notification::NotificationExt;
use tauri_plugin_updater::UpdaterExt;

const MARGIN: u32 = 12;
const TOP_PROCESSES: usize = 5;

#[derive(Clone, Default, Serialize)]
struct Snapshot {
    system: Option<SystemStats>,
    screen: ScreenStatus,
    chips: Vec<Chip>,
    media: Option<media::MediaInfo>,
    show: Show,
}

#[derive(Default)]
struct State {
    snapshot: Mutex<Snapshot>,
    seen: Mutex<HashMap<String, i64>>,
    agents: Mutex<HashMap<Source, Vec<Agent>>>,
    panel: Mutex<panel::PanelRuntime>,
    settings: Mutex<Config>,
    art: Mutex<media::ArtCache>,
}

fn settings(app: &AppHandle) -> Config {
    app.state::<State>().settings.lock().unwrap().clone()
}

fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or_default()
}

fn source_shown(show: Show, source: Source) -> bool {
    match source {
        Source::Orca => show.orca,
        Source::T3 => show.t3,
    }
}

fn refresh_chips(app: &AppHandle, config: &Config) {
    let state = app.state::<State>();
    let show = settings(app).show;
    let chips = {
        let lists = state.agents.lock().unwrap();
        let agents: Vec<Agent> =
            lists.iter().filter(|(source, _)| source_shown(show, **source)).flat_map(|(_, agents)| agents.iter().cloned()).collect();
        let seen = state.seen.lock().unwrap();
        agents::visible_chips(&agents, now_ms(), &seen, config.done_window_mins as i64 * 60_000)
    };
    let mut snapshot = state.snapshot.lock().unwrap();
    if snapshot.chips != chips {
        snapshot.chips = chips.clone();
        let _ = app.emit("orca", chips);
    }
}

#[tauri::command]
fn snapshot(state: tauri::State<State>) -> Snapshot {
    state.snapshot.lock().unwrap().clone()
}

fn mark_done_seen(app: &AppHandle, config: &Config) {
    {
        let state = app.state::<State>();
        let snapshot = state.snapshot.lock().unwrap();
        let mut seen = state.seen.lock().unwrap();
        for chip in snapshot.chips.iter().filter(|c| c.state == ChipState::Done) {
            seen.insert(chip.id.clone(), chip.updated_at_ms);
        }
    }
    refresh_chips(app, config);
}

fn hide_panel_window(app: &AppHandle) {
    let closed = {
        let state = app.state::<State>();
        let mut runtime = state.panel.lock().unwrap();
        let closed = runtime.kind.take();
        if let Some(kind) = closed {
            runtime.last_hidden = Some((kind, now_ms()));
        }
        closed
    };
    if let Some(panel) = app.get_webview_window("panel") {
        let _ = panel.destroy();
    }
    if closed == Some(PanelKind::Orca) {
        let config = app.state::<Config>().inner().clone();
        mark_done_seen(app, &config);
    }
}

#[tauri::command]
async fn media_control(action: media::MediaAction) -> bool {
    tauri::async_runtime::spawn_blocking(move || media::control(action)).await.unwrap_or(false)
}

const UPDATE_EVERY: Duration = Duration::from_secs(6 * 60 * 60);

fn start_updater(app: &AppHandle) {
    if cfg!(debug_assertions) {
        return;
    }
    let handle = app.clone();
    tauri::async_runtime::spawn(async move {
        loop {
            if let Ok(updater) = handle.updater()
                && let Ok(Some(update)) = updater.check().await
                && update.download_and_install(|_, _| {}, || {}).await.is_ok()
            {
                handle.restart();
            }
            tokio::time::sleep(UPDATE_EVERY).await;
        }
    });
}

fn start_media(app: &AppHandle) {
    let handle = app.clone();
    std::thread::spawn(move || {
        let mut last: Option<media::MediaInfo> = None;
        loop {
            let shown = settings(&handle).show.media;
            let now = if shown { media::current() } else { None };
            let media_open = handle.state::<State>().panel.lock().unwrap().kind == Some(PanelKind::Media);
            if media_open {
                let details = if shown {
                    let state = handle.state::<State>();
                    let mut cache = state.art.lock().unwrap();
                    media::details(&mut cache).map(|d| media::MediaDetails { art: None, ..d })
                } else {
                    None
                };
                let _ = handle.emit_to("panel", "media-details", details);
            }
            if now != last {
                handle.state::<State>().snapshot.lock().unwrap().media = now.clone();
                let _ = handle.emit("media", now.clone());
                last = now;
            }
            std::thread::sleep(Duration::from_secs(1));
        }
    });
}

const MENU_ORCA: &str = "orca";
const MENU_T3: &str = "t3";
const MENU_SCREEN: &str = "screen";
const MENU_SYSTEM: &str = "system";
const MENU_MEDIA: &str = "media";
const MENU_NOTIFICATIONS: &str = "notifications";
const MENU_AUTOSTART: &str = "autostart";
const MENU_QUIT: &str = "quit";

#[tauri::command]
fn show_menu(app: AppHandle) -> Result<(), String> {
    use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
    let current = settings(&app);
    let check = |id: &str, label: &str, on: bool| CheckMenuItem::with_id(&app, id, label, true, on, None::<&str>);
    let build = || -> tauri::Result<Menu<tauri::Wry>> {
        Menu::with_items(
            &app,
            &[
                &check(MENU_ORCA, "Orca", current.show.orca)?,
                &check(MENU_T3, "T3 Code", current.show.t3)?,
                &check(MENU_SCREEN, "Screen", current.show.screen)?,
                &check(MENU_SYSTEM, "CPU e RAM", current.show.system)?,
                &check(MENU_MEDIA, "Música", current.show.media)?,
                &PredefinedMenuItem::separator(&app)?,
                &check(MENU_NOTIFICATIONS, "Notificações", current.notifications)?,
                &check(MENU_AUTOSTART, "Iniciar com o Windows", current.autostart)?,
                &PredefinedMenuItem::separator(&app)?,
                &MenuItem::with_id(&app, MENU_QUIT, "Sair", true, None::<&str>)?,
            ],
        )
    };
    let menu = build().map_err(|e| e.to_string())?;
    let bar = app.get_webview_window("bar").ok_or("sem barra")?;
    if let Ok(hwnd) = bar.hwnd() {
        focus::focus_window(hwnd.0 as isize);
    }
    bar.popup_menu(&menu).map_err(|e| e.to_string())
}

fn apply_autostart(app: &AppHandle, on: bool) {
    if cfg!(debug_assertions) {
        return;
    }
    let autostart = app.autolaunch();
    let _ = if on { autostart.enable() } else { autostart.disable() };
}

fn on_menu(app: &AppHandle, id: &str) {
    if id == MENU_QUIT {
        app.exit(0);
        return;
    }
    let updated = {
        let state = app.state::<State>();
        let mut config = state.settings.lock().unwrap();
        match id {
            MENU_ORCA => config.show.orca = !config.show.orca,
            MENU_T3 => config.show.t3 = !config.show.t3,
            MENU_SCREEN => config.show.screen = !config.show.screen,
            MENU_SYSTEM => config.show.system = !config.show.system,
            MENU_MEDIA => config.show.media = !config.show.media,
            MENU_NOTIFICATIONS => config.notifications = !config.notifications,
            MENU_AUTOSTART => config.autostart = !config.autostart,
            _ => return,
        }
        config.clone()
    };
    let _ = config::save(&config::config_path(), &updated);
    if id == MENU_AUTOSTART {
        apply_autostart(app, updated.autostart);
    }
    app.state::<State>().snapshot.lock().unwrap().show = updated.show;
    let _ = app.emit("settings", updated.show);
    refresh_chips(app, &updated);
}

#[tauri::command]
async fn media_volume(level: f32) -> bool {
    tauri::async_runtime::spawn_blocking(move || media::set_current_volume(level)).await.unwrap_or(false)
}

#[tauri::command]
fn media_art(state: tauri::State<State>, key: String) -> Option<String> {
    match &*state.art.lock().unwrap() {
        Some((cached, art)) if *cached == key => art.clone(),
        _ => None,
    }
}

#[tauri::command]
fn hide_panel(app: AppHandle) {
    hide_panel_window(&app);
}

#[tauri::command]
fn panel_kind(state: tauri::State<State>) -> Option<PanelKind> {
    state.panel.lock().unwrap().kind
}

fn panel_window(app: &AppHandle) -> Option<WebviewWindow> {
    if let Some(panel) = app.get_webview_window("panel") {
        return Some(panel);
    }
    let config = app.config().app.windows.iter().find(|w| w.label == "panel")?.clone();
    tauri::WebviewWindowBuilder::from_config(app, &config).ok()?.build().ok()
}

#[tauri::command]
async fn toggle_panel(app: AppHandle, kind: PanelKind, anchor_x: f64) -> Result<(), String> {
    let Some(bar) = app.get_webview_window("bar") else {
        return Ok(());
    };
    let existing = app.get_webview_window("panel");
    let (open_same, blocked) = {
        let state = app.state::<State>();
        let runtime = state.panel.lock().unwrap();
        let visible = existing.as_ref().is_some_and(|p| p.is_visible().unwrap_or(false));
        (runtime.kind == Some(kind) && visible, panel::reopen_blocked(runtime.last_hidden, kind, now_ms()))
    };
    if blocked {
        return Ok(());
    }
    if open_same {
        hide_panel_window(&app);
        return Ok(());
    }
    let scale = bar.scale_factor().unwrap_or(1.0);
    {
        let state = app.state::<State>();
        let mut runtime = state.panel.lock().unwrap();
        runtime.kind = Some(kind);
        runtime.anchor_x = (anchor_x * scale).round() as i32;
        runtime.pending_show = true;
    }
    if existing.is_some() {
        let _ = app.emit_to("panel", "panel-kind", kind);
    } else if panel_window(&app).is_none() {
        app.state::<State>().panel.lock().unwrap().kind = None;
    }
    Ok(())
}

#[tauri::command]
fn panel_height(app: AppHandle, height: f64) {
    let (Some(panel), Some(bar)) = (app.get_webview_window("panel"), app.get_webview_window("bar")) else {
        return;
    };
    let (Ok(position), Ok(size), Ok(Some(monitor))) = (bar.outer_position(), bar.outer_size(), bar.current_monitor()) else {
        return;
    };
    let scale = bar.scale_factor().unwrap_or(1.0);
    let bar_rect = placement::Rect {
        left: position.x,
        top: position.y,
        right: position.x + size.width as i32,
        bottom: position.y + size.height as i32,
    };
    let (anchor_x, show) = {
        let state = app.state::<State>();
        let mut runtime = state.panel.lock().unwrap();
        if runtime.kind.is_none() {
            return;
        }
        (runtime.anchor_x, std::mem::take(&mut runtime.pending_show))
    };
    let rect = panel::panel_rect(
        bar_rect,
        anchor_x,
        (panel::WIDTH * scale).round() as i32,
        (height * scale).round() as i32,
        monitor.position().y,
        monitor.position().x + monitor.size().width as i32,
        placement::scaled_height(panel::GAP, scale),
    );
    let _ = panel.set_size(tauri::PhysicalSize::new((rect.right - rect.left) as u32, (rect.bottom - rect.top) as u32));
    let _ = panel.set_position(tauri::PhysicalPosition::new(rect.left, rect.top));
    if show {
        let _ = panel.show();
        if let Ok(hwnd) = panel.hwnd() {
            focus::focus_window(hwnd.0 as isize);
        }
    }
}

#[tauri::command]
fn open_chat(source: Source, id: String, config: tauri::State<Config>) {
    match source {
        Source::Orca => open_orca(&config),
        Source::T3 => open_t3(&id),
    }
}

fn open_t3(id: &str) {
    focus::bring_t3_to_front();
    if let Some(link) = t3::link(id) {
        focus::open_link(&link);
    }
}

fn open_orca(config: &Config) {
    if !focus::bring_orca_to_front() {
        let cli = orca::resolve_cli(config.orca_cli.as_deref());
        let mut command = std::process::Command::new(cli);
        command.arg("open");
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x0800_0000);
        }
        let _ = command.spawn();
    }
}

#[tauri::command]
async fn reply(source: Source, id: String, text: String, config: tauri::State<'_, Config>) -> Result<(), String> {
    let text = text.trim();
    if text.is_empty() {
        return Err("Escreva uma resposta".into());
    }
    match source {
        Source::Orca => orca::send_reply(&orca::resolve_cli(config.orca_cli.as_deref()), &id, text).await,
        Source::T3 => t3::send_reply(&id, text).await,
    }
}

fn notify(app: &AppHandle, notices: Vec<Notice>) {
    for notice in notices {
        let mut builder = app.notification().builder().title(notice.title);
        if !notice.body.is_empty() {
            builder = builder.body(notice.body);
        }
        let _ = builder.show();
    }
}

const T3_FAILURES_TO_CLEAR: u32 = 3;
const T3_LOOKBACK_SLACK_MS: i64 = 10 * 60_000;

fn start_t3_poller(app: &AppHandle, config: Config) {
    let handle = app.clone();
    let interval = Duration::from_secs(config.t3_poll_secs.max(1));
    let lookback_ms = config.done_window_mins as i64 * 60_000 + T3_LOOKBACK_SLACK_MS;
    tauri::async_runtime::spawn(async move {
        let mut previous: Option<Vec<Agent>> = None;
        let mut failures = 0;
        loop {
            let current = settings(&handle);
            if !current.show.t3 {
                previous = None;
                tokio::time::sleep(interval).await;
                continue;
            }
            match t3::fetch(now_ms() - lookback_ms).await {
                Ok(agents) => {
                    failures = 0;
                    if current.notifications {
                        notify(&handle, agents::transitions(previous.as_deref(), &agents));
                    }
                    previous = Some(agents.clone());
                    handle.state::<State>().agents.lock().unwrap().insert(Source::T3, agents);
                }
                Err(_) => {
                    failures += 1;
                    if failures == T3_FAILURES_TO_CLEAR {
                        previous = None;
                        handle.state::<State>().agents.lock().unwrap().remove(&Source::T3);
                    }
                }
            }
            refresh_chips(&handle, &config);
            tokio::time::sleep(interval).await;
        }
    });
}

fn start_pollers(app: &AppHandle, config: Config) {
    let handle = app.clone();
    let interval = Duration::from_secs(config.system_poll_secs.max(1));
    tauri::async_runtime::spawn(async move {
        let Ok(mut sampler) = system::SystemSampler::new() else {
            return;
        };
        let mut tick: u64 = 0;
        loop {
            tokio::time::sleep(interval).await;
            if !settings(&handle).show.system {
                continue;
            }
            tick += 1;
            let system_open = handle.state::<State>().panel.lock().unwrap().kind == Some(PanelKind::System);
            if system_open && tick % 2 == 0 {
                let top = system::top_processes(&sampler.processes(), TOP_PROCESSES);
                let _ = handle.emit_to("panel", "processes", top);
            }
            let stats = sampler.sample();
            handle.state::<State>().snapshot.lock().unwrap().system = Some(stats.clone());
            let _ = handle.emit("system", stats);
        }
    });

    let handle = app.clone();
    let host = config.screen_host.clone();
    let interval = Duration::from_secs(config.screen_poll_secs.max(5));
    tauri::async_runtime::spawn(async move {
        loop {
            if !settings(&handle).show.screen {
                tokio::time::sleep(interval).await;
                continue;
            }
            let result = mcping::ping_status(&host, Duration::from_secs(5)).await;
            let status = {
                let state = handle.state::<State>();
                let mut snapshot = state.snapshot.lock().unwrap();
                snapshot.screen = match result {
                    Ok((online, favicon)) => snapshot.screen.after_success(online, favicon),
                    Err(_) => snapshot.screen.after_failure(),
                };
                snapshot.screen.clone()
            };
            let _ = handle.emit("screen", status);
            tokio::time::sleep(interval).await;
        }
    });

    let handle = app.clone();
    let cli = orca::resolve_cli(config.orca_cli.as_deref());
    let interval = Duration::from_secs(config.orca_poll_secs.max(1));
    tauri::async_runtime::spawn(async move {
        let mut previous: Option<Vec<Agent>> = None;
        loop {
            let current = settings(&handle);
            if !current.show.orca {
                previous = None;
                tokio::time::sleep(interval).await;
                continue;
            }
            if let Ok(json) = orca::fetch_agents_json(&cli).await {
                let agents = orca::parse_agents(&json);
                let notices = agents::transitions(previous.as_deref(), &agents);
                if current.notifications {
                    notify(&handle, notices);
                }
                previous = agents::next_previous(previous.take(), agents.clone());
                handle.state::<State>().agents.lock().unwrap().insert(Source::Orca, agents);
            }
            refresh_chips(&handle, &config);
            tokio::time::sleep(interval).await;
        }
    });
}

fn start_placement(window: WebviewWindow) {
    let Ok(hwnd) = window.hwnd() else {
        return;
    };
    let raw = hwnd.0 as isize;
    placement::prepare_window(raw);
    placement::own_by_taskbar(raw);
    std::thread::spawn(move || {
        let start_button = placement::StartButton::new();
        let mut start_left = None;
        let mut placed: Option<placement::Rect> = None;
        loop {
            start_left = placement::keep_last_good(start_left, start_button.as_ref().and_then(|b| b.left()));
            let scale = window.scale_factor().unwrap_or(1.0);
            let margin = placement::scaled_height(MARGIN, scale);
            let target = if placement::should_show(placement::fullscreen_busy(), placement::taskbar_autohide()) {
                placement::taskbar_rect().and_then(|t| placement::widget_rect(t, start_left, margin))
            } else {
                None
            };
            match target {
                None => {
                    if placed.is_some() {
                        placement::hide(raw);
                        placed = None;
                    }
                }
                Some(rect) if placed != Some(rect) => {
                    placement::place(raw, rect);
                    placed = Some(rect);
                }
                Some(_) => placement::keep_on_top(raw),
            }
            std::thread::sleep(Duration::from_millis(500));
        }
    });
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let config = config::load(&config::config_path());
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|_, _, _| {}))
        .plugin(tauri_plugin_autostart::init(MacosLauncher::LaunchAgent, None))
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(State {
            settings: Mutex::new(config.clone()),
            snapshot: Mutex::new(Snapshot { show: config.show, ..Default::default() }),
            ..Default::default()
        })
        .on_menu_event(|app, event| on_menu(app, event.id().as_ref()))
        .manage(config.clone())
        .invoke_handler(tauri::generate_handler![snapshot, open_chat, reply, toggle_panel, panel_height, hide_panel, media_control, show_menu, panel_kind, media_art, media_volume])
        .setup(move |app| {
            apply_autostart(app.handle(), config.autostart);
            start_pollers(app.handle(), config.clone());
            start_t3_poller(app.handle(), config.clone());
            start_media(app.handle());
            start_updater(app.handle());
            if let Some(window) = app.get_webview_window("bar") {
                start_placement(window);
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
