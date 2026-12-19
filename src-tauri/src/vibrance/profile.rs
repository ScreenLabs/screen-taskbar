use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

const NAME_LIMIT: usize = 40;
const EXE_LIMIT: usize = 100;
const SHARE_PREFIX: &str = "vibrance:";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Color {
    pub vibrance: i32,
    pub brightness: i32,
    pub contrast: i32,
    pub gamma: i32,
}

impl Default for Color {
    fn default() -> Self {
        Self { vibrance: 50, brightness: 50, contrast: 50, gamma: 100 }
    }
}

impl Color {
    pub fn clamped(self) -> Self {
        Self {
            vibrance: self.vibrance.clamp(0, 100),
            brightness: self.brightness.clamp(0, 100),
            contrast: self.contrast.clamp(0, 100),
            gamma: self.gamma.clamp(30, 280),
        }
    }

    pub fn keeps_ramp(&self) -> bool {
        let untouched = Self::default();
        (self.brightness, self.contrast, self.gamma) == (untouched.brightness, untouched.contrast, untouched.gamma)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Game {
    pub name: String,
    pub exe: String,
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub color: Color,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub enabled: bool,
    pub games: Vec<Game>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Change {
    Enable { on: bool },
    Paint { exe: String, color: Color },
    Add { name: String, exe: String, icon: Option<String> },
    Import { name: String, exe: String, color: Color },
    Remove { exe: String },
}

fn same_exe(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

fn valid_exe(exe: &str) -> bool {
    exe.len() > 4 && exe.len() <= EXE_LIMIT && exe.to_lowercase().ends_with(".exe") && !exe.contains(['\\', '/', ':', '"', '<', '>', '|', '?', '*'])
}

pub fn stem(exe: &str) -> &str {
    exe.rsplit_once('.').map(|(stem, _)| stem).unwrap_or(exe)
}

fn clean_name(name: &str, exe: &str) -> String {
    let name = name.trim();
    let name = if name.is_empty() { stem(exe) } else { name };
    name.chars().filter(|c| !c.is_control()).take(NAME_LIMIT).collect::<String>().trim().to_string()
}

pub fn game_exe(exe: &str) -> &str {
    match exe.to_lowercase().as_str() {
        "valorant.exe" | "riotclientservices.exe" | "riotclientux.exe" | "riot client.exe" => "VALORANT-Win64-Shipping.exe",
        "minecraftlauncher.exe" | "minecraft.exe" | "minecraft.windows.exe" => "javaw.exe",
        _ => exe,
    }
}

impl Settings {
    pub fn find(&self, exe: &str) -> Option<&Game> {
        self.games.iter().find(|game| same_exe(&game.exe, exe))
    }

    fn find_mut(&mut self, exe: &str) -> Option<&mut Game> {
        self.games.iter_mut().find(|game| same_exe(&game.exe, exe))
    }

    fn insert(&mut self, name: &str, exe: &str) -> Option<&mut Game> {
        if !valid_exe(exe) {
            return None;
        }
        if self.find(exe).is_none() {
            self.games.push(Game { name: clean_name(name, exe), exe: exe.to_string(), icon: None, color: Color::default() });
        }
        self.find_mut(exe)
    }

    pub fn apply(&mut self, change: Change) {
        match change {
            Change::Enable { on } => self.enabled = on,
            Change::Paint { exe, color } => {
                if let Some(game) = self.find_mut(&exe) {
                    game.color = color.clamped();
                }
            }
            Change::Add { name, exe, icon } => {
                if let Some(game) = self.insert(&name, game_exe(&exe)) {
                    game.icon = icon.or(game.icon.take());
                }
            }
            Change::Import { name, exe, color } => {
                if let Some(game) = self.insert(&name, &exe) {
                    game.color = color.clamped();
                }
            }
            Change::Remove { exe } => self.games.retain(|game| !same_exe(&game.exe, &exe)),
        }
    }

    fn cleaned(mut self) -> Self {
        let games = std::mem::take(&mut self.games);
        for game in games {
            let (icon, color) = (game.icon, game.color.clamped());
            if self.find(&game.exe).is_none()
                && let Some(kept) = self.insert(&game.name, &game.exe)
            {
                kept.icon = icon;
                kept.color = color;
            }
        }
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Shared {
    pub name: String,
    pub exe: String,
    pub color: Color,
}

pub fn share_code(game: &Game) -> String {
    let Color { vibrance, brightness, contrast, gamma } = game.color;
    format!("{SHARE_PREFIX}{}/{vibrance}/{brightness}/{contrast}/{gamma}/{}", game.exe, game.name)
}

pub fn read_code(text: &str) -> Option<Shared> {
    let line = text[text.find(SHARE_PREFIX)? + SHARE_PREFIX.len()..].lines().next()?;
    let mut parts = line.splitn(6, '/').map(str::trim);
    let exe = parts.next().filter(|exe| valid_exe(exe))?.to_string();
    let mut number = || parts.next()?.parse::<i32>().ok();
    let color = Color { vibrance: number()?, brightness: number()?, contrast: number()?, gamma: number()? }.clamped();
    Some(Shared { name: clean_name(parts.next().unwrap_or_default(), &exe), exe, color })
}

pub fn read_app_profiles(text: &str) -> Vec<(Game, PathBuf)> {
    let mut found: Vec<(Game, PathBuf)> = Vec::new();
    let mut inside = false;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            inside = line == "[game]";
            if inside {
                found.push((Game { name: String::new(), exe: String::new(), icon: None, color: Color::default() }, PathBuf::new()));
            }
            continue;
        }
        let (true, Some((key, value)), Some((game, path))) = (inside, line.split_once('='), found.last_mut()) else {
            continue;
        };
        let value = value.trim();
        let number = value.parse::<i32>();
        match (key.trim(), number) {
            ("name", _) => game.name = value.to_string(),
            ("exe", _) => game.exe = value.to_string(),
            ("path", _) => *path = PathBuf::from(value),
            ("vibrance", Ok(number)) => game.color.vibrance = number,
            ("brightness", Ok(number)) => game.color.brightness = number,
            ("contrast", Ok(number)) => game.color.contrast = number,
            ("gamma", Ok(number)) => game.color.gamma = number,
            _ => {}
        }
    }
    found
}

pub fn load(path: &Path, app_profiles: &Path, icon: impl Fn(&Path) -> Option<String>) -> Settings {
    if path.exists() {
        return std::fs::read_to_string(path).ok().and_then(|text| serde_json::from_str::<Settings>(&text).ok()).unwrap_or_default().cleaned();
    }
    let Ok(text) = std::fs::read_to_string(app_profiles) else {
        return Settings::default();
    };
    let games = read_app_profiles(&text).into_iter().map(|(game, exe)| Game { icon: icon(&exe), ..game }).collect();
    let settings = Settings { enabled: false, games }.cleaned();
    save(path, &settings);
    settings
}

pub fn save<T: Serialize>(path: &Path, value: &T) {
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let Ok(text) = serde_json::to_string(value) else {
        return;
    };
    let fresh = path.with_extension("tmp");
    if std::fs::write(&fresh, text).is_ok() {
        let _ = std::fs::rename(&fresh, path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const APP_INI: &str = "enabled=1\nautostart=0\n\n[game]\nname=VALORANT\nexe=VALORANT-Win64-Shipping.exe\npath=C:\\Jogos\\VALORANT.exe\nvibrance=86\nbrightness=57\ncontrast=64\ngamma=102\n\n[desktop]\nvibrance=99\n\n[game]\nname=\nexe=javaw.exe\nvibrance=900\ngamma=abc\n\n[game]\nname=Sem exe\n";

    fn color(vibrance: i32, brightness: i32, contrast: i32, gamma: i32) -> Color {
        Color { vibrance, brightness, contrast, gamma }
    }

    fn add(name: &str, exe: &str) -> Change {
        Change::Add { name: name.into(), exe: exe.into(), icon: None }
    }

    #[test]
    fn starts_turned_off_without_games() {
        let dir = tempfile::tempdir().unwrap();
        let settings = load(&dir.path().join("vibrance.json"), &dir.path().join("config.ini"), |_| None);
        assert_eq!(settings, Settings { enabled: false, games: Vec::new() });
        assert!(!dir.path().join("vibrance.json").exists());
    }

    #[test]
    fn brings_the_app_profiles_once_and_stays_off() {
        let dir = tempfile::tempdir().unwrap();
        let (path, ini) = (dir.path().join("vibrance.json"), dir.path().join("config.ini"));
        std::fs::write(&ini, APP_INI).unwrap();
        let settings = load(&path, &ini, |exe| exe.ends_with("VALORANT.exe").then(|| "icon".to_string()));
        assert!(!settings.enabled);
        assert_eq!(
            settings.games,
            vec![
                Game { name: "VALORANT".into(), exe: "VALORANT-Win64-Shipping.exe".into(), icon: Some("icon".into()), color: color(86, 57, 64, 102) },
                Game { name: "javaw".into(), exe: "javaw.exe".into(), icon: None, color: color(100, 50, 50, 100) },
            ]
        );
        let mut emptied = settings;
        emptied.games.clear();
        save(&path, &emptied);
        assert!(load(&path, &ini, |_| None).games.is_empty());
    }

    #[test]
    fn saved_games_come_back_clean() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("taskbar").join("vibrance.json");
        let mut settings = Settings::default();
        settings.apply(Change::Enable { on: true });
        settings.apply(add("Jogo", "jogo.exe"));
        save(&path, &settings);
        assert_eq!(load(&path, Path::new("missing"), |_| None), settings);
        std::fs::write(&path, r#"{"enabled":true,"games":[{"name":"A","exe":"a.exe","color":{"vibrance":500}},{"name":"B","exe":"A.EXE"},{"name":"C","exe":"..\\c.exe"}]}"#).unwrap();
        let loaded = load(&path, Path::new("missing"), |_| None);
        assert_eq!(loaded.games, vec![Game { name: "A".into(), exe: "a.exe".into(), icon: None, color: color(100, 50, 50, 100) }]);
        std::fs::write(&path, "oops").unwrap();
        assert_eq!(load(&path, Path::new("missing"), |_| None), Settings::default());
    }

    #[test]
    fn adding_twice_keeps_one_card_and_its_colors() {
        let mut settings = Settings::default();
        settings.apply(add("  Meu jogo  ", "Game.exe"));
        settings.apply(Change::Paint { exe: "game.EXE".into(), color: color(80, 52, 50, 500) });
        settings.apply(Change::Add { name: "Outro nome".into(), exe: "GAME.exe".into(), icon: Some("novo".into()) });
        assert_eq!(settings.games, vec![Game { name: "Meu jogo".into(), exe: "Game.exe".into(), icon: Some("novo".into()), color: color(80, 52, 50, 280) }]);
        settings.apply(Change::Remove { exe: "game.exe".into() });
        assert!(settings.games.is_empty());
    }

    #[test]
    fn launchers_become_the_real_game() {
        let mut settings = Settings::default();
        settings.apply(add("VALORANT", "valorant.exe"));
        settings.apply(add("Minecraft Launcher", "MinecraftLauncher.exe"));
        assert_eq!(settings.games.iter().map(|game| game.exe.as_str()).collect::<Vec<_>>(), ["VALORANT-Win64-Shipping.exe", "javaw.exe"]);
    }

    #[test]
    fn refuses_what_is_not_an_exe_name() {
        let mut settings = Settings::default();
        for exe in ["", ".exe", "game", "..\\game.exe", "c:/game.exe", "ga*me.exe"] {
            settings.apply(add("x", exe));
        }
        assert!(settings.games.is_empty());
    }

    #[test]
    fn a_code_goes_out_and_comes_back() {
        let game = Game { name: "Nome / com barra".into(), exe: "VALORANT-Win64-Shipping.exe".into(), icon: None, color: color(80, 52, 50, 102) };
        let code = share_code(&game);
        assert_eq!(code, "vibrance:VALORANT-Win64-Shipping.exe/80/52/50/102/Nome / com barra");
        let shared = read_code(&format!("olha o meu: {code}\r\noutra linha")).unwrap();
        assert_eq!(shared, Shared { name: game.name.clone(), exe: game.exe.clone(), color: game.color });
        let mut settings = Settings::default();
        settings.apply(Change::Import { name: shared.name, exe: shared.exe, color: shared.color });
        assert_eq!(settings.games, vec![game]);
    }

    #[test]
    fn bad_codes_are_ignored() {
        for text in ["", "oi", "vibrance:", "vibrance:a.exe/1/2/3", "vibrance:a.exe/x/2/3/4/n", "vibrance:c:\\a.exe/1/2/3/4/n", "vibrance:a.txt/1/2/3/4/n"] {
            assert_eq!(read_code(text), None, "{text}");
        }
        assert_eq!(read_code("vibrance:a.exe/900/-5/50/1/"), Some(Shared { name: "a".into(), exe: "a.exe".into(), color: color(100, 0, 50, 30) }));
        assert_eq!(read_code(&format!("vibrance:a.exe/1/2/3/40/{}", "é".repeat(90))).unwrap().name.chars().count(), 40);
    }

    #[test]
    fn only_the_vibrance_slider_keeps_the_ramp() {
        assert!(color(90, 50, 50, 100).keeps_ramp());
        assert!(!color(50, 51, 50, 100).keeps_ramp());
        assert!(!color(50, 50, 50, 101).keeps_ramp());
    }

    #[test]
    fn changes_arrive_as_the_panel_sends_them() {
        let change: Change = serde_json::from_str(r#"{"kind":"paint","exe":"a.exe","color":{"vibrance":70,"brightness":50,"contrast":50,"gamma":100}}"#).unwrap();
        assert!(matches!(change, Change::Paint { exe, color } if exe == "a.exe" && color.vibrance == 70));
        assert!(matches!(serde_json::from_str(r#"{"kind":"enable","on":true}"#).unwrap(), Change::Enable { on: true }));
    }
}
