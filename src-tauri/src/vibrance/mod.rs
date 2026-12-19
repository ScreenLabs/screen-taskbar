mod amd;
mod desktop;
mod icon;
mod nvidia;
mod painter;
mod profile;
mod screen;

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};

use desktop::Front;
use painter::{Painter, Screen};
use profile::{Change, Color, Settings, Shared};
use screen::Displays;

const TICK: Duration = Duration::from_millis(200);
const YIELD_TICK: Duration = Duration::from_secs(2);
const CHECK_EVERY: Duration = Duration::from_secs(3);
const REPLY_LIMIT: Duration = Duration::from_secs(3);

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    on: bool,
    playing: Option<String>,
    name: Option<String>,
    other_app: bool,
    refused: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Preview {
    exe: String,
    color: Color,
    monitor: String,
}

enum Order {
    Follow { settings: Settings, shown: bool },
    Preview(Preview),
    Look { monitor: String, reply: Sender<(Status, bool)> },
    Quit(Sender<()>),
}

#[derive(Default)]
pub struct Control {
    settings: Mutex<Settings>,
    orders: OnceLock<Sender<Order>>,
}

impl Control {
    fn send(&self, order: Order) {
        if let Some(orders) = self.orders.get() {
            let _ = orders.send(order);
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Playing {
    window: isize,
    exe: String,
    monitor: String,
}

#[derive(Default)]
struct Watcher {
    playing: Option<Playing>,
    preview: Option<Preview>,
}

impl Watcher {
    fn follow(&mut self, front: &Front, settings: &Settings, monitor_of: impl Fn(isize) -> Option<String>, on_screen: impl Fn(isize) -> bool) -> Option<(String, Color)> {
        if let Some(game) = settings.find(&front.exe) {
            self.playing = monitor_of(front.window).map(|monitor| Playing { window: front.window, exe: game.exe.clone(), monitor });
        } else if !(front.own || front.passing) || self.playing.as_ref().is_some_and(|playing| settings.find(&playing.exe).is_none() || !on_screen(playing.window)) {
            self.playing = None;
        }
        if !front.own {
            self.preview = None;
        }
        match (&self.playing, &self.preview) {
            (Some(playing), Some(preview)) if playing.exe == preview.exe => Some((playing.monitor.clone(), preview.color)),
            (_, Some(preview)) => Some((preview.monitor.clone(), preview.color)),
            (Some(playing), None) => settings.find(&playing.exe).map(|game| (playing.monitor.clone(), game.color)),
            (None, None) => None,
        }
    }
}

struct Worker<S> {
    settings: Settings,
    shown: bool,
    watcher: Watcher,
    painter: Painter<S>,
    front: Front,
    app_open: fn() -> bool,
    other_app: bool,
    checked: Instant,
}

impl<S: Screen> Worker<S> {
    fn new(painter: Painter<S>, app_open: fn() -> bool) -> Self {
        Self {
            settings: Settings::default(),
            shown: false,
            watcher: Watcher::default(),
            painter,
            front: Front::default(),
            app_open,
            other_app: false,
            checked: Instant::now(),
        }
    }

    fn on(&self) -> bool {
        self.settings.enabled && self.shown
    }

    fn wait(&self) -> Option<Duration> {
        match self.on() && !self.settings.games.is_empty() {
            false => None,
            true if self.other_app => Some(YIELD_TICK),
            true => Some(TICK),
        }
    }

    fn step(&mut self) {
        self.other_app = (self.app_open)();
        if self.other_app {
            self.watcher = Watcher::default();
            self.painter.forget();
            return;
        }
        if self.wait().is_none() {
            self.watcher = Watcher::default();
            self.painter.show(None);
            return;
        }
        let window = desktop::foreground();
        if window != self.front.window || window == 0 {
            self.front = desktop::describe(window);
        }
        let target = self.watcher.follow(&self.front, &self.settings, screen::monitor_of, desktop::on_screen);
        self.painter.show(target.as_ref().map(|(monitor, color)| (monitor.as_str(), *color)));
        if self.checked.elapsed() >= CHECK_EVERY {
            self.checked = Instant::now();
            self.painter.check();
        }
    }

    fn status(&self) -> Status {
        let playing = self.watcher.playing.as_ref().and_then(|playing| self.settings.find(&playing.exe));
        Status {
            on: self.on(),
            playing: playing.map(|game| game.exe.clone()),
            name: playing.map(|game| game.name.clone()),
            other_app: self.other_app,
            refused: self.painter.refused(),
        }
    }
}

fn run(app: &AppHandle, orders: &Receiver<Order>) {
    let mut worker = Worker::new(Painter::new(Displays::default(), file("vibrance-restore.json")), desktop::app_open);
    worker.painter.recover(!desktop::app_open());
    let mut published = Status::default();
    loop {
        let first = match worker.wait() {
            None => orders.recv().map_err(|_| RecvTimeoutError::Disconnected),
            Some(tick) => orders.recv_timeout(tick),
        };
        if matches!(first, Err(RecvTimeoutError::Disconnected)) {
            return;
        }
        let mut looking = Vec::new();
        let mut quitting = None;
        for order in first.into_iter().chain(orders.try_iter()) {
            match order {
                Order::Follow { settings, shown } => {
                    worker.settings = settings;
                    worker.shown = shown;
                    worker.watcher.preview = None;
                }
                Order::Preview(preview) => worker.watcher.preview = Some(preview),
                Order::Look { monitor, reply } => looking.push((monitor, reply)),
                Order::Quit(reply) => quitting = Some(reply),
            }
        }
        if let Some(reply) = quitting {
            worker.painter.show(None);
            let _ = reply.send(());
            return;
        }
        worker.step();
        let status = worker.status();
        for (monitor, reply) in looking {
            let _ = reply.send((status.clone(), worker.painter.has_level(&monitor)));
        }
        if status != published {
            app.state::<crate::State>().snapshot.lock().unwrap().vibrance = status.clone();
            let _ = app.emit("vibrance", status.clone());
            published = status;
        }
    }
}

fn file(name: &str) -> PathBuf {
    crate::config::app_data().join("taskbar").join(name)
}

fn control(app: &AppHandle) -> &Control {
    &app.state::<crate::State>().inner().vibrance
}

pub fn start(app: &AppHandle) {
    let app_profiles = crate::config::app_data().join("Vibrance").join("config.ini");
    let control = control(app);
    *control.settings.lock().unwrap() = profile::load(&file("vibrance.json"), &app_profiles, icon::of_file);
    let (sender, orders) = channel();
    let _ = control.orders.set(sender);
    follow(app);
    let handle = app.clone();
    std::thread::spawn(move || run(&handle, &orders));
}

pub fn follow(app: &AppHandle) {
    let shown = crate::settings(app).show.vibrance;
    let control = control(app);
    let settings = control.settings.lock().unwrap();
    control.send(Order::Follow { settings: settings.clone(), shown });
}

pub fn quit(app: &AppHandle) {
    let (reply, done) = channel();
    control(app).send(Order::Quit(reply));
    let _ = done.recv_timeout(REPLY_LIMIT);
}

#[derive(Serialize)]
pub struct View {
    settings: Settings,
    status: Status,
    gpu: String,
    digital: bool,
}

fn raw(window: &WebviewWindow) -> isize {
    window.hwnd().map(|hwnd| hwnd.0 as isize).unwrap_or_default()
}

#[tauri::command(async)]
pub fn vibrance_view(app: AppHandle, window: WebviewWindow) -> View {
    let control = control(&app);
    let (reply, seen) = channel();
    control.send(Order::Look { monitor: screen::monitor_of(raw(&window)).unwrap_or_default(), reply });
    let (status, digital) = seen.recv_timeout(REPLY_LIMIT).unwrap_or_default();
    View { settings: control.settings.lock().unwrap().clone(), status, gpu: screen::gpu_name(), digital }
}

#[tauri::command(async)]
pub fn vibrance_change(app: AppHandle, window: WebviewWindow, change: Change) -> View {
    {
        let mut settings = control(&app).settings.lock().unwrap();
        settings.apply(change);
        profile::save(&file("vibrance.json"), &*settings);
    }
    follow(&app);
    vibrance_view(app, window)
}

#[tauri::command]
pub fn vibrance_preview(app: AppHandle, window: WebviewWindow, exe: String, color: Color) {
    if let Some(monitor) = screen::monitor_of(raw(&window)) {
        control(&app).send(Order::Preview(Preview { exe, color: color.clamped(), monitor }));
    }
}

#[derive(Serialize)]
pub struct Candidate {
    name: String,
    exe: String,
    icon: Option<String>,
}

#[tauri::command(async)]
pub fn vibrance_windows() -> Vec<Candidate> {
    desktop::open_windows().into_iter().map(|open| Candidate { icon: icon::of_window(open.window), name: open.title, exe: open.exe }).collect()
}

#[tauri::command]
pub async fn vibrance_pick(app: AppHandle, window: WebviewWindow) -> Option<Candidate> {
    let owner = raw(&window);
    let title = crate::i18n::pick_game(crate::i18n::current(crate::settings(&app).language));
    tauri::async_runtime::spawn_blocking(move || {
        let path = desktop::pick_exe(owner, title);
        crate::focus::focus_window(owner);
        let path = path?;
        let exe = path.file_name()?.to_string_lossy().into_owned();
        Some(Candidate { name: profile::stem(&exe).to_string(), icon: icon::of_file(&path), exe })
    })
    .await
    .ok()
    .flatten()
}

#[tauri::command(async)]
pub fn vibrance_share(app: AppHandle, window: WebviewWindow, exe: String) -> bool {
    let code = control(&app).settings.lock().unwrap().find(&exe).map(profile::share_code);
    code.is_some_and(|code| desktop::copy_text(raw(&window), &code))
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Offer {
    #[serde(flatten)]
    shared: Shared,
    known: bool,
}

fn offer(text: &str, settings: &Settings) -> Option<Offer> {
    let shared = profile::read_code(text)?;
    let game = settings.find(&shared.exe);
    (game.map(|game| game.color) != Some(shared.color)).then_some(Offer { known: game.is_some(), shared })
}

#[tauri::command(async)]
pub fn vibrance_offer(app: AppHandle, window: WebviewWindow) -> Option<Offer> {
    let text = desktop::clipboard_text(raw(&window))?;
    offer(&text, &control(&app).settings.lock().unwrap())
}

#[cfg(test)]
mod tests {
    use super::*;

    const GAME: Color = Color { vibrance: 86, brightness: 57, contrast: 64, gamma: 102 };

    fn settings() -> Settings {
        let mut settings = Settings::default();
        for (exe, color) in [("Game.exe", GAME), ("javaw.exe", Color::default())] {
            settings.apply(Change::Import { name: String::new(), exe: exe.into(), color });
        }
        settings
    }

    fn game(window: isize, exe: &str) -> Front {
        Front { window, exe: exe.into(), ..Default::default() }
    }

    fn follow(watcher: &mut Watcher, front: &Front) -> Option<(String, Color)> {
        watcher.follow(front, &settings(), |window| Some(format!("M{window}")), |_| true)
    }

    fn panel() -> Front {
        Front { window: 90, own: true, ..Default::default() }
    }

    #[test]
    fn only_a_listed_game_in_front_gets_colors() {
        let mut watcher = Watcher::default();
        assert_eq!(follow(&mut watcher, &game(1, "chrome.exe")), None);
        assert_eq!(follow(&mut watcher, &game(2, "game.exe")), Some(("M2".into(), GAME)));
        assert_eq!(watcher.playing.as_ref().unwrap().exe, "Game.exe");
        assert_eq!(follow(&mut watcher, &game(1, "chrome.exe")), None);
        assert_eq!(watcher.playing, None);
    }

    #[test]
    fn the_panel_and_the_taskbar_do_not_take_the_colors_away() {
        let mut watcher = Watcher::default();
        let taskbar = Front { window: 91, passing: true, ..Default::default() };
        assert_eq!(follow(&mut watcher, &taskbar), None);
        follow(&mut watcher, &game(2, "game.exe"));
        assert_eq!(follow(&mut watcher, &panel()), Some(("M2".into(), GAME)));
        assert_eq!(follow(&mut watcher, &taskbar), Some(("M2".into(), GAME)));
        assert_eq!(watcher.follow(&taskbar, &settings(), |_| None, |_| false), None);
        assert_eq!(follow(&mut watcher, &taskbar), None);
    }

    #[test]
    fn a_removed_game_lets_go_at_once() {
        let mut watcher = Watcher::default();
        follow(&mut watcher, &game(2, "game.exe"));
        assert_eq!(watcher.follow(&panel(), &Settings::default(), |_| None, |_| true), None);
    }

    #[test]
    fn dragging_shows_the_color_before_saving() {
        let mut watcher = Watcher::default();
        let dragged = Color { vibrance: 10, ..GAME };
        let preview = |exe: &str| Some(Preview { exe: exe.into(), color: dragged, monitor: "PANEL".into() });
        watcher.preview = preview("Game.exe");
        assert_eq!(follow(&mut watcher, &panel()), Some(("PANEL".into(), dragged)));
        assert_eq!(follow(&mut watcher, &game(1, "chrome.exe")), None);
        assert_eq!(watcher.preview, None);
        follow(&mut watcher, &game(2, "game.exe"));
        watcher.preview = preview("Game.exe");
        assert_eq!(follow(&mut watcher, &panel()), Some(("M2".into(), dragged)));
        watcher.preview = preview("javaw.exe");
        assert_eq!(follow(&mut watcher, &panel()), Some(("PANEL".into(), dragged)));
    }

    #[test]
    fn an_offer_only_shows_when_it_brings_something_new() {
        let code = "vibrance:game.exe/86/57/64/102/Meu jogo";
        assert_eq!(offer(code, &settings()), None);
        assert!(!offer(code, &Settings::default()).unwrap().known);
        assert!(offer("vibrance:game.exe/80/57/64/102/Meu jogo", &settings()).unwrap().known);
        assert_eq!(offer("nada aqui", &settings()), None);
    }

    #[test]
    #[ignore]
    fn live_colors_the_window_in_front() {
        let dir = tempfile::tempdir().unwrap();
        let front = desktop::describe(desktop::foreground());
        let monitor = screen::monitor_of(front.window).unwrap();
        let level = || Displays::default().level(&monitor).unwrap();
        let before = level();
        let color = Color { vibrance: before + 2, ..Default::default() };
        let mut worker = Worker::new(Painter::new(Displays::default(), dir.path().join("restore.json")), || false);
        worker.shown = true;
        worker.settings.apply(Change::Import { name: "Jogo".into(), exe: front.exe.clone(), color });
        worker.step();
        assert_eq!((worker.wait(), level()), (None, before));
        worker.settings.apply(Change::Enable { on: true });
        let started = Instant::now();
        worker.step();
        println!("{} on {monitor}: {before} -> {} in {:?}", front.exe, level(), started.elapsed());
        assert_eq!((worker.status().playing, level()), (Some(front.exe), color.vibrance));
        let started = Instant::now();
        (0..100).for_each(|_| worker.step());
        println!("idle tick {:?}", started.elapsed() / 100);
        worker.app_open = || true;
        worker.step();
        assert!(worker.status().other_app && worker.wait() == Some(YIELD_TICK));
        assert_eq!(level(), color.vibrance);
        worker.painter.show(Some((&monitor, Color { vibrance: before, ..Default::default() })));
        assert_eq!(level(), before);
    }
}
