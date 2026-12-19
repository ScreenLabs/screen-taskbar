use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use super::profile::{self, Color};

pub const RAMP_SIZE: usize = 768;
const RAMP_SLACK: u16 = 1024;
const LEVEL_SLACK: u32 = 1;

pub type Ramp = [u16; RAMP_SIZE];

pub trait Screen {
    fn level(&mut self, monitor: &str) -> Option<i32>;
    fn set_level(&mut self, monitor: &str, level: i32) -> bool;
    fn ramp(&mut self, monitor: &str) -> Option<Ramp>;
    fn set_ramp(&mut self, monitor: &str, ramp: &Ramp) -> bool;
}

pub fn ramp_of(color: &Color) -> Ramp {
    let gamma = f64::from(color.gamma) / 100.0;
    let contrast = 0.5 + f64::from(color.contrast) / 100.0;
    let brightness = f64::from(color.brightness - 50) / 100.0;
    std::array::from_fn(|i| {
        let value = (((i % 256) as f64 / 255.0).powf(1.0 / gamma) - 0.5) * contrast + 0.5 + brightness;
        (value.clamp(0.0, 1.0) * 65535.0).round() as u16
    })
}

fn same_ramp(a: &Ramp, b: &Ramp) -> bool {
    a.iter().zip(b).all(|(a, b)| a.abs_diff(*b) <= RAMP_SLACK)
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Before {
    monitor: String,
    level: Option<i32>,
    ramp: Option<Vec<u16>>,
}

impl Before {
    fn ramp(&self) -> Ramp {
        self.ramp.as_deref().and_then(|ramp| ramp.try_into().ok()).unwrap_or_else(|| ramp_of(&Color::default()))
    }
}

struct Held {
    before: Before,
    color: Color,
    bent: bool,
    refused: bool,
}

pub struct Painter<S> {
    screen: S,
    restore_path: PathBuf,
    held: Option<Held>,
}

impl<S: Screen> Painter<S> {
    pub fn new(screen: S, restore_path: PathBuf) -> Self {
        Self { screen, restore_path, held: None }
    }

    pub fn refused(&self) -> bool {
        self.held.as_ref().is_some_and(|held| held.refused)
    }

    pub fn has_level(&mut self, monitor: &str) -> bool {
        self.screen.level(monitor).is_some()
    }

    pub fn recover(&mut self, put_back: bool) {
        let before = std::fs::read_to_string(&self.restore_path).ok().and_then(|text| serde_json::from_str::<Before>(&text).ok());
        if let (true, Some(before)) = (put_back, before) {
            self.put_back(&before, true);
        }
        let _ = std::fs::remove_file(&self.restore_path);
    }

    pub fn forget(&mut self) {
        if self.held.take().is_some() {
            let _ = std::fs::remove_file(&self.restore_path);
        }
    }

    pub fn show(&mut self, target: Option<(&str, Color)>) {
        let same_monitor = matches!((&self.held, target), (Some(held), Some((monitor, _))) if held.before.monitor == monitor);
        if !same_monitor && let Some(held) = self.held.take() {
            self.put_back(&held.before, held.bent);
            let _ = std::fs::remove_file(&self.restore_path);
        }
        let Some((monitor, color)) = target else {
            return;
        };
        match &self.held {
            Some(held) if held.color == color => {}
            Some(held) => {
                let (before, old) = (held.before.clone(), held.color);
                self.paint(before, Some(old), color);
            }
            None => {
                let before = Before { monitor: monitor.to_string(), level: self.screen.level(monitor), ramp: self.screen.ramp(monitor).map(|ramp| ramp.to_vec()) };
                profile::save(&self.restore_path, &before);
                self.paint(before, None, color);
            }
        }
    }

    pub fn check(&mut self) {
        let Some(held) = &self.held else {
            return;
        };
        let monitor = held.before.monitor.clone();
        if held.before.level.is_some() && self.screen.level(&monitor).is_some_and(|level| level.abs_diff(held.color.vibrance) > LEVEL_SLACK) {
            self.screen.set_level(&monitor, held.color.vibrance);
        }
        if held.refused || held.color.keeps_ramp() {
            return;
        }
        let wanted = ramp_of(&held.color);
        if self.screen.ramp(&monitor).is_some_and(|ramp| !same_ramp(&ramp, &wanted)) {
            self.screen.set_ramp(&monitor, &wanted);
        }
    }

    fn paint(&mut self, before: Before, old: Option<Color>, color: Color) {
        if before.level.is_some() && old.is_none_or(|old| old.vibrance != color.vibrance) {
            self.screen.set_level(&before.monitor, color.vibrance);
        }
        let ramp = |color: &Color| (!color.keeps_ramp()).then(|| ramp_of(color));
        let (old_ramp, new_ramp) = (old.as_ref().and_then(ramp), ramp(&color));
        let bent = new_ramp.is_some() || self.held.as_ref().is_some_and(|held| held.bent);
        let mut refused = self.refused();
        if old_ramp != new_ramp {
            refused = !self.screen.set_ramp(&before.monitor, &new_ramp.unwrap_or_else(|| before.ramp())) && new_ramp.is_some();
        }
        self.held = Some(Held { before, color, bent, refused });
    }

    fn put_back(&mut self, before: &Before, bent: bool) {
        if let Some(level) = before.level {
            self.screen.set_level(&before.monitor, level);
        }
        if bent {
            self.screen.set_ramp(&before.monitor, &before.ramp());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[derive(Default)]
    struct Fake {
        levels: HashMap<String, i32>,
        ramps: HashMap<String, Ramp>,
        writes: usize,
        refuses: bool,
    }

    impl Screen for Fake {
        fn level(&mut self, monitor: &str) -> Option<i32> {
            self.levels.get(monitor).copied()
        }
        fn set_level(&mut self, monitor: &str, level: i32) -> bool {
            self.writes += 1;
            self.levels.insert(monitor.into(), level).is_some()
        }
        fn ramp(&mut self, monitor: &str) -> Option<Ramp> {
            self.ramps.get(monitor).copied()
        }
        fn set_ramp(&mut self, monitor: &str, ramp: &Ramp) -> bool {
            self.writes += 1;
            if !self.refuses {
                self.ramps.insert(monitor.into(), *ramp);
            }
            !self.refuses
        }
    }

    const GAME: Color = Color { vibrance: 86, brightness: 57, contrast: 64, gamma: 102 };
    const CALIBRATED: Color = Color { vibrance: 50, brightness: 48, contrast: 50, gamma: 97 };

    fn painter(dir: &tempfile::TempDir) -> Painter<Fake> {
        let mut screen = Fake::default();
        for monitor in ["A", "B"] {
            screen.levels.insert(monitor.into(), 60);
            screen.ramps.insert(monitor.into(), ramp_of(&CALIBRATED));
        }
        Painter::new(screen, dir.path().join("vibrance-restore.json"))
    }

    fn seen(painter: &Painter<Fake>, monitor: &str) -> (i32, Ramp) {
        (painter.screen.levels[monitor], painter.screen.ramps[monitor])
    }

    #[test]
    fn default_ramp_is_a_straight_line() {
        let ramp = ramp_of(&Color::default());
        assert_eq!((ramp[0], ramp[255], ramp[256], ramp[767]), (0, 65535, 0, 65535));
        assert!((0..256).all(|i| ramp[i].abs_diff((i * 257) as u16) <= 1));
        let brighter = ramp_of(&Color { brightness: 60, ..Color::default() });
        assert_eq!((brighter[0], brighter[255]), (6554, 65535));
    }

    #[test]
    fn leaving_the_game_brings_back_what_was_there() {
        let dir = tempfile::tempdir().unwrap();
        let mut painter = painter(&dir);
        painter.show(Some(("A", GAME)));
        assert_eq!(seen(&painter, "A"), (86, ramp_of(&GAME)));
        assert_eq!(seen(&painter, "B"), (60, ramp_of(&CALIBRATED)));
        assert!(painter.restore_path.exists());
        painter.show(None);
        assert_eq!(seen(&painter, "A"), (60, ramp_of(&CALIBRATED)));
        assert!(!painter.restore_path.exists());
    }

    #[test]
    fn moving_to_another_monitor_frees_the_first() {
        let dir = tempfile::tempdir().unwrap();
        let mut painter = painter(&dir);
        painter.show(Some(("A", GAME)));
        painter.show(Some(("B", GAME)));
        assert_eq!(seen(&painter, "A"), (60, ramp_of(&CALIBRATED)));
        assert_eq!(seen(&painter, "B"), (86, ramp_of(&GAME)));
    }

    #[test]
    fn writes_only_what_changed() {
        let dir = tempfile::tempdir().unwrap();
        let mut painter = painter(&dir);
        painter.show(None);
        assert_eq!(painter.screen.writes, 0);
        painter.show(Some(("A", GAME)));
        assert_eq!(painter.screen.writes, 2);
        painter.show(Some(("A", GAME)));
        painter.check();
        assert_eq!(painter.screen.writes, 2);
        painter.show(Some(("A", Color { vibrance: 70, ..GAME })));
        assert_eq!(painter.screen.writes, 3);
    }

    #[test]
    fn only_vibrance_leaves_the_calibration_alone() {
        let dir = tempfile::tempdir().unwrap();
        let mut painter = painter(&dir);
        let soft = Color { vibrance: 80, ..Color::default() };
        painter.show(Some(("A", soft)));
        painter.show(None);
        assert_eq!(painter.screen.writes, 2);
        painter.show(Some(("A", soft)));
        assert_eq!(seen(&painter, "A"), (80, ramp_of(&CALIBRATED)));
        painter.show(Some(("A", GAME)));
        painter.show(Some(("A", soft)));
        assert_eq!(seen(&painter, "A"), (80, ramp_of(&CALIBRATED)));
    }

    #[test]
    fn colors_reset_by_someone_else_come_back() {
        let dir = tempfile::tempdir().unwrap();
        let mut painter = painter(&dir);
        painter.show(Some(("A", GAME)));
        painter.screen.levels.insert("A".into(), 50);
        painter.screen.ramps.insert("A".into(), ramp_of(&Color::default()));
        painter.check();
        assert_eq!(seen(&painter, "A"), (86, ramp_of(&GAME)));
    }

    #[test]
    fn a_crash_is_undone_on_the_next_start() {
        let dir = tempfile::tempdir().unwrap();
        let mut crashed = painter(&dir);
        crashed.show(Some(("A", GAME)));
        let mut next = Painter::new(crashed.screen, dir.path().join("vibrance-restore.json"));
        next.recover(true);
        assert_eq!(seen(&next, "A"), (60, ramp_of(&CALIBRATED)));
        assert!(!next.restore_path.exists());
        let writes = next.screen.writes;
        next.recover(true);
        assert_eq!(next.screen.writes, writes);
    }

    #[test]
    fn a_crash_is_left_alone_when_the_vibrance_app_took_over() {
        let dir = tempfile::tempdir().unwrap();
        let mut crashed = painter(&dir);
        crashed.show(Some(("A", GAME)));
        let mut next = Painter::new(crashed.screen, dir.path().join("vibrance-restore.json"));
        next.recover(false);
        assert_eq!(seen(&next, "A"), (86, ramp_of(&GAME)));
        assert!(!next.restore_path.exists());
    }

    #[test]
    fn forgetting_changes_nothing_on_screen() {
        let dir = tempfile::tempdir().unwrap();
        let mut painter = painter(&dir);
        painter.show(Some(("A", GAME)));
        painter.forget();
        painter.show(None);
        assert_eq!(seen(&painter, "A"), (86, ramp_of(&GAME)));
        assert!(!painter.restore_path.exists());
    }

    #[test]
    fn a_refused_ramp_is_told_and_not_insisted_on() {
        let dir = tempfile::tempdir().unwrap();
        let mut painter = painter(&dir);
        painter.screen.refuses = true;
        painter.show(Some(("A", GAME)));
        assert!(painter.refused());
        let writes = painter.screen.writes;
        painter.check();
        assert_eq!(painter.screen.writes, writes);
        painter.screen.refuses = false;
        painter.show(Some(("A", Color { contrast: 55, ..GAME })));
        assert!(!painter.refused());
    }

    #[test]
    fn a_gpu_without_vibrance_still_gets_the_ramp() {
        let dir = tempfile::tempdir().unwrap();
        let mut painter = painter(&dir);
        painter.screen.levels.clear();
        painter.show(Some(("A", GAME)));
        assert!(painter.screen.levels.is_empty());
        assert_eq!(painter.screen.ramps["A"], ramp_of(&GAME));
        painter.show(None);
        assert!(painter.screen.levels.is_empty());
        assert_eq!(painter.screen.ramps["A"], ramp_of(&CALIBRATED));
    }
}
