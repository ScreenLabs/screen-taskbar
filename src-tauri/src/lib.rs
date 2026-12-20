mod agents;
mod config;
mod filedrop;
mod focus;
mod island;
mod gpu;
mod guard;
mod i18n;
mod legacy;
mod loopback;
mod mcping;
mod mic;
mod network;
mod obs;
mod media;
mod orca;
mod parts;
mod panel;
mod placement;
mod processes;
mod spectrum;
mod system;
mod update;
mod t3;
mod tray;
mod vibrance;

use agents::{Agent, Chip, ChipState, Notice, ReplyError, Source};
use config::{Config, Show, Widget};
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
    settings: BarSettings,
    update: Option<UpdateOffer>,
    mic: Option<bool>,
    obs: Option<obs::ObsStatus>,
    tray: usize,
    vibrance: vibrance::Status,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
struct UpdateOffer {
    version: String,
    notes: Option<String>,
}

fn update_offer(version: &str, body: Option<&str>) -> UpdateOffer {
    let notes = body.map(str::trim).filter(|text| !text.is_empty()).map(String::from);
    UpdateOffer { version: version.to_string(), notes }
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct BarSettings {
    show: Show,
    order: Vec<Widget>,
    parts: std::collections::BTreeMap<String, bool>,
    chat_colors: config::ChatColors,
    accent: String,
    visualizer: bool,
    lang: i18n::Lang,
}

fn bar_settings(config: &Config) -> BarSettings {
    BarSettings {
        show: config.show,
        order: config.order.clone(),
        parts: parts::merged(&config.parts),
        chat_colors: config.chat_colors.clone(),
        accent: config.accent.clone(),
        visualizer: config.visualizer,
        lang: i18n::current(config.language),
    }
}

#[derive(Default)]
struct State {
    snapshot: Mutex<Snapshot>,
    seen: Mutex<HashMap<String, i64>>,
    agents: Mutex<HashMap<Source, Vec<Agent>>>,
    panel: Mutex<panel::PanelRuntime>,
    settings: Mutex<Config>,
    art: Mutex<media::ArtCache>,
    menu_anchor: Mutex<Option<(String, f64)>>,
    pending_update: Mutex<Option<(tauri_plugin_updater::Update, i64)>>,
    installing: std::sync::atomic::AtomicBool,
    mic_gate: mic::MicGate,
    bars_visible: std::sync::atomic::AtomicBool,
    vibrance: vibrance::Control,
}

fn settings(app: &AppHandle) -> Config {
    app.state::<State>().settings.lock().unwrap().clone()
}

fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or_default()
}


fn refresh_chips(app: &AppHandle, config: &Config) {
    let state = app.state::<State>();
    let show = settings(app).show;
    let chips = {
        let lists = state.agents.lock().unwrap();
        let agents: Vec<Agent> =
            lists.iter().filter(|(source, _)| show.source_on(**source)).flat_map(|(_, agents)| agents.iter().cloned()).collect();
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
            runtime.last_hidden = Some((kind, runtime.anchor_bar.clone(), now_ms()));
        }
        closed
    };
    if let Some(panel) = app.get_webview_window("panel") {
        let _ = panel.hide();
        let _ = app.emit_to("panel", "panel-hidden", ());
    }
    if closed == Some(PanelKind::Orca) {
        let config = app.state::<Config>().inner().clone();
        mark_done_seen(app, &config);
    }
    if closed == Some(PanelKind::Vibrance) {
        vibrance::follow(app);
    }
}

#[tauri::command]
async fn media_control(action: media::MediaAction) -> bool {
    tauri::async_runtime::spawn_blocking(move || media::control(action)).await.unwrap_or(false)
}

const UPDATE_TICK: Duration = Duration::from_secs(60);
const PANEL_WARMUP: Duration = Duration::from_secs(2);

fn offer_update(app: &AppHandle, update: tauri_plugin_updater::Update) -> String {
    let version = update.version.clone();
    let state = app.state::<State>();
    let mut pending = state.pending_update.lock().unwrap();
    let fresh = pending.as_ref().is_none_or(|(current, _)| current.version != version);
    if fresh {
        *pending = Some((update, now_ms()));
    }
    let offer = update_offer(&version, pending.as_ref().and_then(|(update, _)| update.body.as_deref()));
    drop(pending);
    state.snapshot.lock().unwrap().update = Some(offer.clone());
    let _ = app.emit("update", Some(offer));
    if fresh {
        let config = settings(app);
        announce(app, vec![island::update_island(i18n::current(config.language), &version)], config.notify_sound);
    }
    version
}

fn install_pending(app: &AppHandle) {
    use std::sync::atomic::Ordering;
    let Some((update, _)) = app.state::<State>().pending_update.lock().unwrap().clone() else {
        return;
    };
    if app.state::<State>().installing.swap(true, Ordering::SeqCst) {
        return;
    }
    let _ = app.emit("update-installing", update.version.clone());
    let handle = app.clone();
    tauri::async_runtime::spawn(async move {
        guard::quitting();
        if update.download_and_install(|_, _| {}, || {}).await.is_ok() {
            handle.restart();
        }
        guard::not_quitting();
        handle.state::<State>().installing.store(false, Ordering::SeqCst);
        let _ = handle.emit("update", Some(update_offer(&update.version, update.body.as_deref())));
    });
}

fn any_fullscreen() -> bool {
    placement::taskbars(config::Monitors::All).iter().any(|taskbar| placement::fullscreen_on(taskbar.monitor))
}

#[tauri::command]
fn install_update(app: AppHandle) {
    install_pending(&app);
}

const UPDATE_CHECK_FAILED: &str = "update_check_failed";

#[tauri::command]
async fn check_update(app: AppHandle) -> Result<Option<String>, String> {
    let updater = app.updater().map_err(|_| UPDATE_CHECK_FAILED.to_string())?;
    match updater.check().await {
        Ok(Some(update)) => Ok(Some(offer_update(&app, update))),
        Ok(None) => Ok(None),
        Err(_) => Err(UPDATE_CHECK_FAILED.into()),
    }
}

fn start_updater(app: &AppHandle) {
    if cfg!(debug_assertions) {
        return;
    }
    let handle = app.clone();
    tauri::async_runtime::spawn(async move {
        let mut last_check: Option<i64> = None;
        loop {
            let now = now_ms();
            if update::check_due(last_check, now) {
                last_check = Some(now);
                if let Ok(updater) = handle.updater()
                    && let Ok(Some(update)) = updater.check().await
                {
                    offer_update(&handle, update);
                }
            }
            let found_at = handle.state::<State>().pending_update.lock().unwrap().as_ref().map(|(_, at)| *at);
            if let Some(found_at) = found_at
                && update::auto_install_due(found_at, now_ms(), any_fullscreen())
            {
                install_pending(&handle);
            }
            tokio::time::sleep(UPDATE_TICK).await;
        }
    });
}

fn publish_mic(app: &AppHandle, muted: Option<bool>) {
    let state = app.state::<State>();
    let mut snapshot = state.snapshot.lock().unwrap();
    if snapshot.mic != muted {
        snapshot.mic = muted;
        let _ = app.emit("mic", muted);
    }
}

#[tauri::command]
async fn toggle_mic(app: AppHandle) -> Option<bool> {
    let muted = tauri::async_runtime::spawn_blocking(mic::toggle).await.ok().flatten();
    app.state::<State>().mic_gate.bump();
    if muted.is_some() {
        publish_mic(&app, muted);
    }
    muted
}

#[tauri::command]
async fn focus_obs() -> bool {
    tauri::async_runtime::spawn_blocking(focus::bring_obs_to_front).await.unwrap_or(false)
}

const OBS_RETRY: Duration = Duration::from_secs(5);

fn start_obs(app: &AppHandle) {
    let handle = app.clone();
    std::thread::spawn(move || {
        let mut client: Option<obs::ObsClient> = None;
        let mut last_try: Option<std::time::Instant> = None;
        let mut issue = obs::ObsIssue::Unreachable;
        loop {
            let open = settings(&handle).show.obs && obs::alive(client.is_some(), || obs::running().is_some());
            let status = if !open {
                client = None;
                last_try = None;
                None
            } else {
                if client.is_none() && last_try.is_none_or(|at| at.elapsed() >= OBS_RETRY) {
                    last_try = Some(std::time::Instant::now());
                    let obs_settings = obs::load_settings();
                    issue = if !obs_settings.enabled {
                        obs::ObsIssue::ServerOff
                    } else {
                        match obs::ObsClient::connect(&obs_settings) {
                            Ok(connected) => {
                                client = Some(connected);
                                obs::ObsIssue::Unreachable
                            }
                            Err(obs::ConnectError::WrongPassword) => obs::ObsIssue::WrongPassword,
                            Err(obs::ConnectError::Unreachable) => obs::ObsIssue::Unreachable,
                        }
                    };
                }
                match client.as_mut().map(|c| c.status()) {
                    Some(Ok(status)) => Some(status),
                    Some(Err(_)) => {
                        client = None;
                        issue = obs::ObsIssue::Unreachable;
                        Some(obs::ObsStatus::problem(issue))
                    }
                    None => Some(obs::ObsStatus::problem(issue)),
                }
            };
            let state = handle.state::<State>();
            let mut snapshot = state.snapshot.lock().unwrap();
            let previous = snapshot.obs;
            if previous != status {
                snapshot.obs = status;
                let _ = handle.emit("obs", status);
            }
            drop(snapshot);
            if previous != status {
                let config = settings(&handle);
                announce(&handle, island::obs_islands(i18n::current(config.language), previous.as_ref(), status.as_ref()), config.notify_sound);
            }
            std::thread::sleep(obs::poll_delay(open));
        }
    });
}

fn emit_spectrum(app: &AppHandle, values: [f32; 5]) {
    let rounded = values.map(|value| (value * 100.0).round() / 100.0);
    let _ = app.emit_filter("spectrum", rounded, |target| matches!(target, tauri::EventTarget::WebviewWindow { label } if label.starts_with("bar-")));
}

fn start_visualizer(app: &AppHandle) {
    use std::sync::atomic::Ordering;
    use std::time::Instant;
    let handle = app.clone();
    std::thread::spawn(move || {
        let mut capture: Option<loopback::Capture> = None;
        let mut failed_at: Option<Instant> = None;
        let mut samples: Vec<f32> = Vec::with_capacity(spectrum::FFT_SIZE * 4);
        let mut smoother = spectrum::Smoother::default();
        let mut quiet = true;
        let mut last_audio = Instant::now();
        let mut checked_at = Instant::now();
        loop {
            let config = settings(&handle);
            let state = handle.state::<State>();
            let playing = state.snapshot.lock().unwrap().media.as_ref().is_some_and(|media| media.playing);
            let wanted = config.visualizer && config.show.media && playing && state.bars_visible.load(Ordering::SeqCst);
            if !wanted {
                capture = None;
                if !quiet {
                    emit_spectrum(&handle, [0.0; 5]);
                    smoother = spectrum::Smoother::default();
                    samples.clear();
                    quiet = true;
                }
                std::thread::sleep(Duration::from_millis(500));
                continue;
            }
            if capture.is_none() && spectrum::retry_due(failed_at, Instant::now()) {
                capture = loopback::Capture::open();
                if capture.is_none() {
                    failed_at = Some(Instant::now());
                }
                last_audio = Instant::now();
                checked_at = Instant::now();
            }
            if spectrum::retry_due(Some(checked_at), Instant::now()) {
                checked_at = Instant::now();
                if capture.as_ref().is_some_and(|active| !active.is_default()) {
                    capture = None;
                    failed_at = None;
                }
            }
            if let Some(active) = capture.as_mut() {
                let before = samples.len();
                if active.read(&mut samples).is_ok() {
                    if samples.len() > before {
                        last_audio = Instant::now();
                    } else {
                        spectrum::pad_gap(&mut samples, last_audio.elapsed(), Duration::from_millis(33), active.sample_rate());
                    }
                    if samples.len() > spectrum::FFT_SIZE * 2 {
                        samples.drain(..samples.len() - spectrum::FFT_SIZE);
                    }
                    emit_spectrum(&handle, smoother.step(spectrum::bands(&samples, active.sample_rate())));
                    quiet = false;
                } else {
                    capture = None;
                    failed_at = Some(Instant::now());
                    samples.clear();
                    emit_spectrum(&handle, [0.0; 5]);
                }
            }
            std::thread::sleep(Duration::from_millis(33));
        }
    });
}

fn start_media(app: &AppHandle) {
    let handle = app.clone();
    std::thread::spawn(move || {
        let mut last: Option<media::MediaInfo> = None;
        loop {
            let show = settings(&handle).show;
            let seen = handle.state::<State>().mic_gate.read();
            let muted = if show.mic { mic::muted() } else { None };
            if handle.state::<State>().mic_gate.current(seen) {
                publish_mic(&handle, muted);
            }
            let shown = show.media;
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

const MENU_SETTINGS: &str = "settings";
const MENU_QUIT: &str = "quit";

#[tauri::command]
fn show_menu(app: AppHandle, window: WebviewWindow, anchor_x: f64) -> Result<(), String> {
    use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
    let lang = i18n::current(settings(&app).language);
    let build = || -> tauri::Result<Menu<tauri::Wry>> {
        Menu::with_items(
            &app,
            &[
                &MenuItem::with_id(&app, MENU_SETTINGS, i18n::menu_settings(lang), true, None::<&str>)?,
                &PredefinedMenuItem::separator(&app)?,
                &MenuItem::with_id(&app, MENU_QUIT, i18n::menu_quit(lang), true, None::<&str>)?,
            ],
        )
    };
    let menu = build().map_err(|e| e.to_string())?;
    *app.state::<State>().menu_anchor.lock().unwrap() = Some((window.label().to_string(), anchor_x));
    if let Ok(hwnd) = window.hwnd() {
        focus::focus_window(hwnd.0 as isize);
    }
    // Ancorado no topo da barra o menu abre inteiro acima dela, e a barra (sempre no topo) não cobre os itens.
    window.popup_menu_at(&menu, tauri::LogicalPosition::new(anchor_x, 0.0)).map_err(|e| e.to_string())
}

fn apply_autostart(app: &AppHandle, on: bool) {
    if cfg!(debug_assertions) {
        return;
    }
    let autostart = app.autolaunch();
    let _ = if on { autostart.enable() } else { autostart.disable() };
}

fn on_menu(app: &AppHandle, id: &str) {
    match id {
        MENU_QUIT => {
            guard::quitting();
            app.exit(0);
        }
        MENU_SETTINGS => {
            let Some((label, anchor_x)) = app.state::<State>().menu_anchor.lock().unwrap().take() else {
                return;
            };
            let handle = app.clone();
            tauri::async_runtime::spawn(async move {
                if let Some(bar) = handle.get_webview_window(&label) {
                    open_panel(&handle, &bar, PanelKind::Settings, anchor_x);
                }
            });
        }
        _ => {}
    }
}

fn publish_settings(app: &AppHandle, config: &Config) {
    let bar = bar_settings(config);
    app.state::<State>().snapshot.lock().unwrap().settings = bar.clone();
    let _ = app.emit("settings", bar);
    let _ = app.emit_to("panel", "config", config.clone());
}

#[tauri::command]
fn get_settings(app: AppHandle) -> Config {
    settings(&app)
}

#[tauri::command]
fn set_settings(app: AppHandle, config: Config) -> Config {
    let mut config = config;
    config.order = config::normalize_order(&config.order);
    config.accent = config::normalize_accent(&config.accent);
    config.parts = parts::clean(&config.parts);
    let previous = {
        let state = app.state::<State>();
        let mut stored = state.settings.lock().unwrap();
        std::mem::replace(&mut *stored, config.clone())
    };
    let _ = config::save(&config::config_path(), &config);
    if previous.autostart != config.autostart {
        apply_autostart(&app, config.autostart);
    }
    if previous.show.vibrance != config.show.vibrance {
        vibrance::follow(&app);
    }
    publish_settings(&app, &config);
    refresh_chips(&app, &config);
    config
}

#[tauri::command]
async fn media_volume(level: f32) -> bool {
    tauri::async_runtime::spawn_blocking(move || media::set_master_volume(level)).await.unwrap_or(false)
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
async fn toggle_panel(app: AppHandle, window: WebviewWindow, kind: PanelKind, anchor_x: f64) -> Result<(), String> {
    open_panel(&app, &window, kind, anchor_x);
    Ok(())
}

fn open_panel(app: &AppHandle, bar: &WebviewWindow, kind: PanelKind, anchor_x: f64) {
    let label = bar.label().to_string();
    let existing = app.get_webview_window("panel");
    let (open_same, blocked) = {
        let state = app.state::<State>();
        let runtime = state.panel.lock().unwrap();
        let visible = existing.as_ref().is_some_and(|p| p.is_visible().unwrap_or(false));
        (
            runtime.kind == Some(kind) && runtime.anchor_bar == label && visible,
            panel::reopen_blocked(runtime.last_hidden.as_ref(), kind, &label, now_ms()),
        )
    };
    if blocked {
        return;
    }
    if open_same {
        hide_panel_window(app);
        return;
    }
    let scale = bar.scale_factor().unwrap_or(1.0);
    {
        let state = app.state::<State>();
        let mut runtime = state.panel.lock().unwrap();
        runtime.kind = Some(kind);
        runtime.anchor_x = (anchor_x * scale).round() as i32;
        runtime.anchor_bar = label;
        runtime.pending_show = true;
    }
    if existing.is_some() {
        let _ = app.emit_to("panel", "panel-kind", kind);
    } else if panel_window(app).is_none() {
        app.state::<State>().panel.lock().unwrap().kind = None;
    }
}

#[tauri::command]
fn panel_height(app: AppHandle, height: f64) {
    let anchor_bar = app.state::<State>().panel.lock().unwrap().anchor_bar.clone();
    let (Some(panel), Some(bar)) = (app.get_webview_window("panel"), app.get_webview_window(&anchor_bar)) else {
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
async fn reply(source: Source, id: String, text: String, config: tauri::State<'_, Config>) -> Result<(), ReplyError> {
    let text = text.trim();
    if text.is_empty() {
        return Err(ReplyError::Empty);
    }
    match source {
        Source::Orca => orca::send_reply(&orca::resolve_cli(config.orca_cli.as_deref()), &id, text).await,
        Source::T3 => t3::send_reply(&id, text).await,
    }
}

fn notify(app: &AppHandle, notices: Vec<Notice>, sound: bool) {
    if notices.is_empty() {
        return;
    }
    let lang = i18n::current(settings(app).language);
    announce(app, notices.iter().map(|notice| island::from_notice(lang, notice)).collect(), sound);
}

fn announce(app: &AppHandle, islands: Vec<island::Island>, sound: bool) {
    if islands.is_empty() {
        return;
    }
    let bars_visible = app.state::<State>().bars_visible.load(std::sync::atomic::Ordering::SeqCst);
    if island::use_island(bars_visible) {
        if sound {
            play_notification_sound();
        }
        for island in islands {
            let _ = app.emit_filter("island", island, |target| matches!(target, tauri::EventTarget::WebviewWindow { label } if label.starts_with("bar-")));
        }
        return;
    }
    for island in islands {
        let mut builder = app.notification().builder().title(island.title);
        if sound {
            builder = builder.sound("Default");
        }
        if !island.body.is_empty() {
            builder = builder.body(island.body);
        }
        let _ = builder.show();
    }
}

fn play_notification_sound() {
    use windows::Win32::Media::Audio::{PlaySoundW, SND_ALIAS, SND_ASYNC, SND_NODEFAULT};
    unsafe {
        let _ = PlaySoundW(windows::core::w!("Notification.Default"), None, SND_ALIAS | SND_ASYNC | SND_NODEFAULT);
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
        let mut reader = t3::Reader::default();
        loop {
            let current = settings(&handle);
            if !current.show.source_on(Source::T3) {
                previous = None;
                reader.stop();
                tokio::time::sleep(interval).await;
                continue;
            }
            match reader.fetch(now_ms() - lookback_ms).await {
                Ok(agents) => {
                    failures = 0;
                    let notices = agents::transitions(previous.as_deref(), &agents);
                    notify(&handle, agents::wanted_notices(notices, current.notify_waiting, current.notify_done), current.notify_sound);
                    previous = Some(agents::carry_missing_waiting(previous.take(), &agents));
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
        let mut gpu: Option<gpu::GpuSampler> = None;
        let mut net = network::NetSampler::new();
        let mut tick: u64 = 0;
        loop {
            tokio::time::sleep(interval).await;
            let show = settings(&handle).show;
            if !show.gpu {
                gpu = None;
            } else if gpu.is_none() {
                gpu = gpu::GpuSampler::new();
            }
            if !show.network {
                net = network::NetSampler::new();
            }
            if !(show.system || show.gpu || show.network) {
                continue;
            }
            tick += 1;
            let system_open = handle.state::<State>().panel.lock().unwrap().kind == Some(PanelKind::System);
            if system_open && tick % 2 == 0 {
                let top = system::top_processes(&sampler.processes(), TOP_PROCESSES);
                let _ = handle.emit_to("panel", "processes", top);
            }
            let mut stats = sampler.sample();
            stats.gpu_percent = gpu.as_mut().and_then(|g| g.sample());
            stats.net = if show.network { net.sample() } else { None };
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
            if !current.show.source_on(Source::Orca) {
                previous = None;
                tokio::time::sleep(interval).await;
                continue;
            }
            if let Ok(json) = orca::fetch_agents_json(&cli).await {
                let agents = orca::parse_agents(&json);
                let notices = agents::transitions(previous.as_deref(), &agents);
                notify(&handle, agents::wanted_notices(notices, current.notify_waiting, current.notify_done), current.notify_sound);
                previous = agents::next_previous(previous.take(), agents.clone());
                handle.state::<State>().agents.lock().unwrap().insert(Source::Orca, agents);
            }
            refresh_chips(&handle, &config);
            tokio::time::sleep(interval).await;
        }
    });
}

fn create_bar(app: &AppHandle, label: &str, tray: isize) {
    let Some(mut config) = app.config().app.windows.iter().find(|w| w.label == "bar").cloned() else {
        return;
    };
    config.label = label.to_string();
    let Ok(builder) = tauri::WebviewWindowBuilder::from_config(app, &config) else {
        return;
    };
    let Ok(window) = builder.build() else {
        return;
    };
    if let Ok(hwnd) = window.hwnd() {
        let raw = hwnd.0 as isize;
        placement::prepare_window(raw);
        placement::own_by_taskbar(raw, tray);
    }
    let handle = app.clone();
    let bar = label.to_string();
    window.on_window_event(move |event| {
        let tauri::WindowEvent::DragDrop(drag) = event else {
            return;
        };
        match drag {
            tauri::DragDropEvent::Enter { .. } => {
                let _ = handle.emit_to(bar.as_str(), "tray-drag", true);
            }
            tauri::DragDropEvent::Leave => {
                let _ = handle.emit_to(bar.as_str(), "tray-drag", false);
            }
            tauri::DragDropEvent::Drop { paths, .. } => {
                let _ = handle.emit_to(bar.as_str(), "tray-drag", false);
                let incoming: Vec<String> = paths.iter().map(|p| p.to_string_lossy().into_owned()).collect();
                let path = tray::tray_path();
                store_tray(&handle, tray::add(&tray::load(&path), &incoming));
            }
            _ => {}
        }
    });
}

fn cover_bar(app: &AppHandle, label: &str, raw: isize) {
    let hover_app = app.clone();
    let hover_label = label.to_string();
    let drop_app = app.clone();
    let hover: filedrop::Hover = std::sync::Arc::new(move |on| {
        let _ = hover_app.emit_to(hover_label.as_str(), "tray-drag", on);
    });
    let dropped: filedrop::Dropped = std::sync::Arc::new(move |paths| store_tray(&drop_app, tray::add(&tray::load(&tray::tray_path()), &paths)));
    let _ = app.run_on_main_thread(move || filedrop::cover(raw, hover, dropped));
}

fn store_tray(app: &AppHandle, list: Vec<String>) {
    tray::save(&tray::tray_path(), &list);
    app.state::<State>().snapshot.lock().unwrap().tray = list.len();
    let _ = app.emit("tray", list.len());
}

fn current_tray() -> Vec<String> {
    tray::prune(&tray::load(&tray::tray_path()), |path| std::path::Path::new(path).exists())
}

#[tauri::command(async)]
fn tray_list(app: AppHandle) -> Vec<tray::TrayItem> {
    let saved = tray::load(&tray::tray_path());
    let list = match tray::pruned(&saved, |path| std::path::Path::new(path).exists()) {
        Some(kept) => {
            store_tray(&app, kept.clone());
            kept
        }
        None => saved,
    };
    list.iter().map(|path| tray::describe(path, std::path::Path::new(path).is_dir())).collect()
}

#[tauri::command(async)]
fn tray_remove(app: AppHandle, path: String) {
    store_tray(&app, current_tray().into_iter().filter(|item| *item != path).collect());
}

#[tauri::command(async)]
fn tray_clear(app: AppHandle) {
    store_tray(&app, Vec::new());
}

#[tauri::command]
fn drag_icon() -> String {
    let path = std::env::temp_dir().join("taskbar-drag.png");
    if !path.exists() {
        let _ = std::fs::write(&path, include_bytes!("../icons/32x32.png"));
    }
    path.to_string_lossy().into_owned()
}

#[tauri::command]
fn tray_open(path: String) {
    use std::os::windows::process::CommandExt;
    let _ = std::process::Command::new("explorer.exe").arg(&path).creation_flags(0x0800_0000).spawn();
}

fn remove_bar(app: &AppHandle, label: &str) {
    let anchored = app.state::<State>().panel.lock().unwrap().anchor_bar == label;
    if anchored {
        hide_panel_window(app);
    }
    if let Some(window) = app.get_webview_window(label) {
        let _ = window.destroy();
    }
}

fn start_placement(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        let start_button = placement::StartButton::new();
        let mut start_left: HashMap<isize, i32> = HashMap::new();
        let mut placed: HashMap<String, placement::Rect> = HashMap::new();
        loop {
            let bars = placement::taskbars(settings(&app).monitors);
            let wanted: Vec<String> = bars.iter().map(|t| placement::bar_label(t.hwnd)).collect();
            let existing: Vec<String> = app.webview_windows().into_keys().filter(|label| label.starts_with("bar-")).collect();
            let (create, destroy) = placement::reconcile(&existing, &wanted);
            for label in destroy {
                placed.remove(&label);
                remove_bar(&app, &label);
            }
            for taskbar in bars.iter().filter(|t| create.contains(&placement::bar_label(t.hwnd))) {
                create_bar(&app, &placement::bar_label(taskbar.hwnd), taskbar.hwnd);
            }
            let trays: Vec<isize> = bars.iter().map(|t| t.hwnd).collect();
            start_left.retain(|tray, _| trays.contains(tray));
            if let Some(button) = &start_button {
                button.forget(&trays);
            }
            let autohide = placement::taskbar_autohide();
            for taskbar in &bars {
                let label = placement::bar_label(taskbar.hwnd);
                let Some(window) = app.get_webview_window(&label) else {
                    continue;
                };
                let Ok(hwnd) = window.hwnd() else {
                    continue;
                };
                let raw = hwnd.0 as isize;
                cover_bar(&app, &label, raw);
                let read = start_button.as_ref().and_then(|b| b.left(taskbar.hwnd));
                if let Some(left) = placement::keep_last_good(start_left.get(&taskbar.hwnd).copied(), read) {
                    start_left.insert(taskbar.hwnd, left);
                }
                let scale = window.scale_factor().unwrap_or(1.0);
                let margin = placement::scaled_height(MARGIN, scale);
                let target = if placement::should_show(placement::fullscreen_on(taskbar.monitor), autohide) {
                    placement::widget_rect(taskbar.rect, taskbar.monitor, start_left.get(&taskbar.hwnd).copied(), margin)
                } else {
                    None
                };
                match target {
                    None => {
                        if placed.remove(&label).is_some() {
                            placement::hide(raw);
                        }
                    }
                    Some(rect) if placed.get(&label) != Some(&rect) => {
                        placement::place(raw, rect);
                        placed.insert(label, rect);
                    }
                    Some(_) => placement::keep_on_top(raw),
                }
            }
            app.state::<State>().bars_visible.store(!placed.is_empty(), std::sync::atomic::Ordering::SeqCst);
            std::thread::sleep(Duration::from_millis(500));
        }
    });
}

pub use guard::GUARD_ARG;

pub fn guard(pid: u32) {
    guard::run(pid);
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    guard::watch_panics();
    config::adopt_old_config(&config::old_config_path(), &config::config_path());
    let config = config::load(&config::config_path());
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|_, _, _| {}))
        .plugin(tauri_plugin_autostart::init(MacosLauncher::LaunchAgent, None))
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_drag::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(State {
            settings: Mutex::new(config.clone()),
            snapshot: Mutex::new(Snapshot { settings: bar_settings(&config), tray: tray::load(&tray::tray_path()).len(), ..Default::default() }),
            ..Default::default()
        })
        .on_menu_event(|app, event| on_menu(app, event.id().as_ref()))
        .manage(config.clone())
        .invoke_handler(tauri::generate_handler![snapshot, open_chat, reply, toggle_panel, panel_height, hide_panel, media_control, show_menu, panel_kind, media_art, media_volume, get_settings, set_settings, install_update, check_update, toggle_mic, focus_obs, tray_list, tray_remove, tray_clear, tray_open, drag_icon, vibrance::vibrance_view, vibrance::vibrance_change, vibrance::vibrance_preview, vibrance::vibrance_windows, vibrance::vibrance_pick, vibrance::vibrance_share, vibrance::vibrance_offer])
        .setup(move |app| {
            guard::not_quitting();
            if !cfg!(debug_assertions) {
                std::thread::spawn(legacy::remove_old_install);
                guard::record(&format!("app started pid={}", std::process::id()));
                guard::spawn();
            }
            apply_autostart(app.handle(), config.autostart);
            start_pollers(app.handle(), config.clone());
            start_t3_poller(app.handle(), config.clone());
            start_media(app.handle());
            start_visualizer(app.handle());
            start_obs(app.handle());
            vibrance::start(app.handle());
            start_updater(app.handle());
            start_placement(app.handle());
            let ready = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(PANEL_WARMUP).await;
                if ready.get_webview_window("panel").is_none() {
                    panel_window(&ready);
                }
            });
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while running tauri application")
        .run(|app, event| match event {
            tauri::RunEvent::ExitRequested { code, api, .. } => {
                if keep_running(code) {
                    api.prevent_exit();
                } else {
                    guard::record(&format!("exit requested code={code:?}"));
                }
            }
            tauri::RunEvent::Exit => vibrance::quit(app),
            _ => {}
        });
}

fn keep_running(code: Option<i32>) -> bool {
    code.is_none()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closing_the_last_bar_keeps_the_app_running() {
        assert!(keep_running(None));
        assert!(!keep_running(Some(0)));
    }

    #[test]
    fn update_offer_trims_notes() {
        assert_eq!(update_offer("0.4.0", Some("  \n ")).notes, None);
        assert_eq!(update_offer("0.4.0", None).notes, None);
        assert_eq!(update_offer("0.4.0", Some("\n- Mic\n")).notes.as_deref(), Some("- Mic"));
    }

    #[test]
    fn bar_settings_carries_order_and_parts() {
        let mut config = Config::default();
        config.parts = [("screen.word".to_string(), false)].into_iter().collect();
        config.show.gpu = false;
        let bar = bar_settings(&config);
        assert!(!bar.parts["screen.word"] && !bar.show.gpu);
        config.chat_colors.done = "verde".into();
        assert_eq!(bar_settings(&config).chat_colors.done, "verde");
        assert_eq!(bar.parts.len(), 27);
        assert_eq!(bar.order, config::Widget::ALL.to_vec());
    }

    #[test]
    fn bar_settings_carry_the_chosen_language() {
        let mut config = Config::default();
        config.language = config::Language::Pt;
        assert_eq!(bar_settings(&config).lang, i18n::Lang::Pt);
        config.language = config::Language::En;
        assert_eq!(serde_json::to_value(bar_settings(&config)).unwrap()["lang"], "en");
        config.language = config::Language::Auto;
        assert_eq!(bar_settings(&config).lang, i18n::system());
    }
}
