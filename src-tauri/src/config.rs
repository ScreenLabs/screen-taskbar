use crate::agents::Source;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub screen_host: String,
    pub screen_poll_secs: u64,
    pub orca_poll_secs: u64,
    pub t3_poll_secs: u64,
    pub system_poll_secs: u64,
    pub done_window_mins: u64,
    pub orca_cli: Option<String>,
    #[serde(skip_serializing)]
    pub notifications: Option<bool>,
    pub notify_waiting: bool,
    pub notify_done: bool,
    pub notify_sound: bool,
    pub autostart: bool,
    #[serde(skip_serializing)]
    pub compact: Option<bool>,
    pub monitors: Monitors,
    #[serde(deserialize_with = "lenient_order")]
    pub order: Vec<Widget>,
    pub visualizer: bool,
    pub show: Show,
    #[serde(deserialize_with = "lenient_accent")]
    pub accent: String,
    #[serde(deserialize_with = "lenient_language")]
    pub language: Language,
    #[serde(deserialize_with = "lenient_parts")]
    pub parts: BTreeMap<String, bool>,
    pub chat_colors: ChatColors,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ChatColors {
    #[serde(deserialize_with = "lenient_accent")]
    pub waiting: String,
    #[serde(deserialize_with = "lenient_accent")]
    pub working: String,
    #[serde(deserialize_with = "lenient_accent")]
    pub done: String,
}

impl Default for ChatColors {
    fn default() -> Self {
        Self { waiting: ACCENTS[0].to_string(), working: ACCENTS[0].to_string(), done: ACCENTS[0].to_string() }
    }
}

#[derive(Deserialize)]
#[serde(untagged)]
enum RawBool {
    Bool(bool),
    Other(serde::de::IgnoredAny),
}

#[derive(Deserialize)]
#[serde(untagged)]
enum RawParts {
    Table(BTreeMap<String, RawBool>),
    Other(serde::de::IgnoredAny),
}

fn lenient_parts<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<BTreeMap<String, bool>, D::Error> {
    Ok(match RawParts::deserialize(deserializer)? {
        RawParts::Table(table) => table
            .into_iter()
            .filter_map(|(id, value)| match value {
                RawBool::Bool(on) => Some((id, on)),
                RawBool::Other(_) => None,
            })
            .collect(),
        RawParts::Other(_) => BTreeMap::new(),
    })
}

pub const ACCENTS: [&str; 9] = ["padrao", "azul", "verde", "roxo", "rosa", "laranja", "vermelho", "ciano", "amarelo"];

pub fn normalize_accent(value: &str) -> String {
    let value = value.trim().to_lowercase();
    let hex = value.strip_prefix('#').is_some_and(|digits| digits.len() == 6 && digits.chars().all(|c| c.is_ascii_hexdigit()));
    if hex || ACCENTS.contains(&value.as_str()) { value } else { ACCENTS[0].to_string() }
}

#[derive(Deserialize)]
#[serde(untagged)]
enum RawAccent {
    Name(String),
    Other(serde::de::IgnoredAny),
}

fn lenient_accent<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<String, D::Error> {
    Ok(match RawAccent::deserialize(deserializer)? {
        RawAccent::Name(name) => normalize_accent(&name),
        RawAccent::Other(_) => ACCENTS[0].to_string(),
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Widget {
    Orca,
    Screen,
    System,
    Gpu,
    Network,
    Media,
    Mic,
    Obs,
    Tray,
    Vibrance,
}

impl Widget {
    pub const ALL: [Widget; 10] = [
        Widget::Orca,
        Widget::Screen,
        Widget::System,
        Widget::Gpu,
        Widget::Network,
        Widget::Media,
        Widget::Mic,
        Widget::Obs,
        Widget::Tray,
        Widget::Vibrance,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Monitors {
    #[default]
    All,
    Primary,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    Auto,
    Pt,
    En,
}

pub fn parse_language(value: &str) -> Language {
    match value.trim().to_lowercase().as_str() {
        "pt" => Language::Pt,
        "en" => Language::En,
        _ => Language::Auto,
    }
}

fn lenient_language<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<Language, D::Error> {
    Ok(match RawAccent::deserialize(deserializer)? {
        RawAccent::Name(name) => parse_language(&name),
        RawAccent::Other(_) => Language::Auto,
    })
}

fn lenient_order<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<Vec<Widget>, D::Error> {
    let names = Vec::<String>::deserialize(deserializer)?;
    Ok(names.iter().filter_map(|name| Widget::deserialize(serde::de::value::StrDeserializer::<serde::de::value::Error>::new(name)).ok()).collect())
}

pub fn normalize_order(order: &[Widget]) -> Vec<Widget> {
    let mut result: Vec<Widget> = Vec::with_capacity(Widget::ALL.len());
    for widget in order.iter().chain(Widget::ALL.iter()) {
        if !result.contains(widget) {
            result.push(*widget);
        }
    }
    result
}

fn migrate(mut config: Config) -> Config {
    if config.notifications.take() == Some(false) {
        config.notify_waiting = false;
        config.notify_done = false;
    }
    config.order = normalize_order(&config.order);
    if config.compact.take() == Some(true) && config.parts.is_empty() {
        config.parts = crate::parts::from_compact();
    }
    config.parts = crate::parts::clean(&config.parts);
    config
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Show {
    pub chats: bool,
    pub orca: bool,
    pub t3: bool,
    pub screen: bool,
    pub system: bool,
    pub gpu: bool,
    pub network: bool,
    pub media: bool,
    pub mic: bool,
    pub obs: bool,
    pub tray: bool,
    pub vibrance: bool,
}

impl Show {
    pub fn source_on(&self, source: Source) -> bool {
        self.chats
            && match source {
                Source::Orca => self.orca,
                Source::T3 => self.t3,
            }
    }
}

impl Default for Show {
    fn default() -> Self {
        Self { chats: true, orca: true, t3: true, screen: true, system: true, gpu: true, network: true, media: true, mic: true, obs: true, tray: true, vibrance: true }
    }
}

impl Default for Config {
    fn default() -> Self {
        Self {
            screen_host: "redescreen.com".into(),
            screen_poll_secs: 30,
            orca_poll_secs: 3,
            t3_poll_secs: 3,
            system_poll_secs: 1,
            done_window_mins: 30,
            orca_cli: None,
            notifications: None,
            notify_waiting: true,
            notify_done: true,
            notify_sound: false,
            autostart: true,
            compact: None,
            monitors: Monitors::All,
            order: Widget::ALL.to_vec(),
            visualizer: true,
            show: Show::default(),
            accent: ACCENTS[0].to_string(),
            language: Language::Auto,
            parts: BTreeMap::new(),
            chat_colors: ChatColors::default(),
        }
    }
}

pub(crate) fn app_data() -> PathBuf {
    std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir)
}

pub fn config_path() -> PathBuf {
    app_data().join("taskbar").join("config.toml")
}

pub fn old_config_path() -> PathBuf {
    app_data().join("screen-taskbar").join("config.toml")
}

pub fn adopt_old_config(old: &Path, new: &Path) {
    if new.exists() || !old.exists() {
        return;
    }
    if let Some(parent) = new.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = std::fs::copy(old, new);
}

pub fn load(path: &Path) -> Config {
    match std::fs::read_to_string(path) {
        Ok(text) => migrate(toml::from_str(&text).unwrap_or_default()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            let config = Config::default();
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            if let Ok(text) = toml::to_string(&config) {
                let _ = std::fs::write(path, text);
            }
            config
        }
        Err(_) => Config::default(),
    }
}

pub fn save(path: &Path, config: &Config) -> anyhow::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, toml::to_string(config)?)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn chat_colors_default_to_today() {
        let config = Config::default();
        assert_eq!((config.chat_colors.waiting.as_str(), config.chat_colors.working.as_str(), config.chat_colors.done.as_str()), ("padrao", "padrao", "padrao"));
    }

    #[test]
    fn chat_colors_survive_a_bad_value() {
        let path = temp_file("config.toml");
        fs::write(&path, "accent = \"roxo\"\n[chat_colors]\nworking = \"verde\"\ndone = \"chartreuse\"\nwaiting = 3\n").unwrap();
        let config = load(&path);
        assert_eq!(config.chat_colors.working, "verde");
        assert_eq!(config.chat_colors.done, "padrao");
        assert_eq!(config.chat_colors.waiting, "padrao");
        assert_eq!(config.accent, "roxo");
    }

    #[test]
    fn compact_becomes_parts() {
        let path = temp_file("config.toml");
        fs::write(&path, "compact = true\n").unwrap();
        let config = load(&path);
        assert_eq!(config.parts, crate::parts::from_compact());
        assert_eq!(config.compact, None);
    }

    #[test]
    fn saved_config_drops_compact() {
        let path = temp_file("config.toml");
        fs::write(&path, "compact = true\n").unwrap();
        let config = load(&path);
        save(&path, &config).unwrap();
        let text = fs::read_to_string(&path).unwrap();
        assert!(!text.contains("compact"));
        assert_eq!(load(&path).parts, crate::parts::from_compact());
    }

    #[test]
    fn parts_survive_bad_values() {
        let path = temp_file("config.toml");
        fs::write(&path, "accent = \"roxo\"\n[parts]\n\"screen.word\" = false\n\"cpu\" = 3\nbogus = false\n").unwrap();
        let config = load(&path);
        assert_eq!(config.parts, [("screen.word".to_string(), false)].into_iter().collect());
        assert_eq!(config.accent, "roxo");
    }

    fn temp_file(name: &str) -> PathBuf {
        let dir = tempfile::tempdir().unwrap().keep();
        dir.join(name)
    }

    #[test]
    fn missing_file_gives_defaults_and_writes_it() {
        let path = temp_file("sub/config.toml");
        let config = load(&path);
        assert_eq!(config, Config::default());
        assert_eq!(config.screen_host, "redescreen.com");
        assert_eq!(config.screen_poll_secs, 30);
        assert_eq!(config.orca_poll_secs, 3);
        assert_eq!(config.t3_poll_secs, 3);
        assert_eq!(config.system_poll_secs, 1);
        assert_eq!(config.done_window_mins, 30);
        assert_eq!(config.orca_cli, None);
        assert!(path.exists());
    }

    #[test]
    fn partial_file_overrides_only_given_keys() {
        let path = temp_file("config.toml");
        fs::write(&path, "screen_poll_secs = 10\n").unwrap();
        let config = load(&path);
        assert_eq!(config.screen_poll_secs, 10);
        assert_eq!(config.screen_host, "redescreen.com");
    }

    #[test]
    fn invalid_toml_gives_defaults_and_keeps_file() {
        let path = temp_file("config.toml");
        fs::write(&path, "{{nope").unwrap();
        let config = load(&path);
        assert_eq!(config, Config::default());
        assert_eq!(fs::read_to_string(&path).unwrap(), "{{nope");
    }

    #[test]
    fn defaults_show_everything() {
        let config = Config::default();
        assert_eq!(config.show, Show { chats: true, orca: true, t3: true, screen: true, system: true, gpu: true, network: true, media: true, mic: true, obs: true, tray: true, vibrance: true });
        assert!(config.notify_waiting);
        assert!(config.autostart);
    }

    #[test]
    fn partial_show_keeps_others() {
        let path = temp_file("config.toml");
        fs::write(&path, "[show]\nmedia = false\n").unwrap();
        let config = load(&path);
        assert_eq!(config.show, Show { chats: true, orca: true, t3: true, screen: true, system: true, gpu: true, network: true, media: false, mic: true, obs: true, tray: true, vibrance: true });
        assert!(config.notify_waiting);
    }

    #[test]
    fn save_round_trips() {
        let path = temp_file("config.toml");
        let mut config = Config::default();
        config.show.orca = false;
        config.notify_done = false;
        save(&path, &config).unwrap();
        assert_eq!(load(&path), config);
    }

    #[test]
    fn defaults_v3() {
        let config = Config::default();
        assert_eq!(config.order, Widget::ALL.to_vec());
        assert_eq!(config.monitors, Monitors::All);
        assert!(config.parts.is_empty() && config.compact.is_none());
        assert!(config.notify_waiting && config.notify_done && !config.notify_sound);
        assert!(config.show.gpu && config.show.network);
    }

    #[test]
    fn old_notifications_off_migrates() {
        let path = temp_file("config.toml");
        fs::write(&path, "notifications = false\n").unwrap();
        let config = load(&path);
        assert!(!config.notify_waiting && !config.notify_done);
    }

    #[test]
    fn order_is_repaired() {
        let path = temp_file("config.toml");
        fs::write(&path, "order = [\"media\", \"bogus\", \"media\", \"orca\"]\n").unwrap();
        let config = load(&path);
        assert_eq!(config.order, vec![Widget::Media, Widget::Orca, Widget::Screen, Widget::System, Widget::Gpu, Widget::Network, Widget::Mic, Widget::Obs, Widget::Tray, Widget::Vibrance]);
    }

    #[test]
    fn monitors_primary_round_trips() {
        let path = temp_file("config.toml");
        let mut config = Config::default();
        config.monitors = Monitors::Primary;
        config.parts = [("screen.word".to_string(), false)].into_iter().collect();
        config.order = vec![Widget::Network, Widget::Orca, Widget::Screen, Widget::System, Widget::Gpu, Widget::Media, Widget::Obs, Widget::Mic, Widget::Tray, Widget::Vibrance];
        save(&path, &config).unwrap();
        assert_eq!(load(&path), config);
    }

    #[test]
    fn hidden_chats_keep_their_sources() {
        let path = temp_file("config.toml");
        fs::write(&path, "[show]\nchats = false\nt3 = false\n").unwrap();
        let show = load(&path).show;
        assert!(show.orca && !show.t3 && !show.chats);
        assert!(!show.source_on(Source::Orca));
        assert!(Show::default().source_on(Source::Orca));
        assert!(!Show { t3: false, ..Show::default() }.source_on(Source::T3));
    }

    #[test]
    fn visualizer_defaults_on() {
        assert!(Config::default().visualizer);
        let path = temp_file("config.toml");
        fs::write(&path, "compact = true\n").unwrap();
        assert!(load(&path).visualizer);
    }

    #[test]
    fn tray_widget_defaults_on() {
        let config = Config::default();
        assert!(config.show.tray);
        assert_eq!(config.order.last(), Some(&Widget::Vibrance));
    }

    #[test]
    fn defaults_v4() {
        let config = Config::default();
        assert!(config.show.mic && config.show.obs);
        assert_eq!(config.accent, "padrao");
        assert_eq!(config.order[config.order.len() - 4..], [Widget::Mic, Widget::Obs, Widget::Tray, Widget::Vibrance]);
    }

    #[test]
    fn old_order_gets_new_widgets() {
        let path = temp_file("config.toml");
        fs::write(&path, "order = [\"media\", \"orca\"]\n").unwrap();
        let config = load(&path);
        assert_eq!(config.order[config.order.len() - 4..], [Widget::Mic, Widget::Obs, Widget::Tray, Widget::Vibrance]);
        assert!(config.show.mic && config.show.obs);
    }

    #[test]
    fn unknown_accent_falls_back() {
        let path = temp_file("config.toml");
        fs::write(&path, "accent = \"chartreuse\"\ncompact = true\n").unwrap();
        let config = load(&path);
        assert_eq!(config.accent, "padrao");
        assert_eq!(config.parts, crate::parts::from_compact());
    }

    #[test]
    fn accent_round_trips() {
        let path = temp_file("config.toml");
        let mut config = Config::default();
        config.accent = "roxo".into();
        save(&path, &config).unwrap();
        assert_eq!(load(&path).accent, "roxo");
    }

    #[test]
    fn custom_accent_round_trips() {
        let path = temp_file("config.toml");
        fs::write(&path, "accent = \"#FF8800\"\n").unwrap();
        assert_eq!(load(&path).accent, "#ff8800");
    }

    #[test]
    fn bad_hex_accent_falls_back() {
        assert_eq!(normalize_accent("#ff88"), "padrao");
        assert_eq!(normalize_accent("#gg8800"), "padrao");
        assert_eq!(normalize_accent("azul"), "azul");
        assert_eq!(normalize_accent("Verde"), "verde");
    }

    #[test]
    fn non_string_accent_keeps_other_settings() {
        let path = temp_file("config.toml");
        fs::write(&path, "accent = 3\ncompact = true\n").unwrap();
        let config = load(&path);
        assert_eq!(config.accent, "padrao");
        assert_eq!(config.parts, crate::parts::from_compact());
    }

    #[test]
    fn language_defaults_to_auto() {
        assert_eq!(Config::default().language, Language::Auto);
        let path = temp_file("config.toml");
        fs::write(&path, "compact = true\n").unwrap();
        assert_eq!(load(&path).language, Language::Auto);
    }

    #[test]
    fn language_round_trips() {
        let path = temp_file("config.toml");
        let mut config = Config::default();
        config.language = Language::En;
        save(&path, &config).unwrap();
        assert!(fs::read_to_string(&path).unwrap().contains("language = \"en\""));
        assert_eq!(load(&path).language, Language::En);
    }

    #[test]
    fn language_is_read_leniently() {
        let path = temp_file("config.toml");
        fs::write(&path, "language = \" PT \"\n").unwrap();
        assert_eq!(load(&path).language, Language::Pt);
    }

    #[test]
    fn unknown_language_keeps_other_settings() {
        let path = temp_file("config.toml");
        fs::write(&path, "language = \"es\"\ncompact = true\n").unwrap();
        let config = load(&path);
        assert_eq!(config.language, Language::Auto);
        assert_eq!(config.parts, crate::parts::from_compact());
        fs::write(&path, "language = 3\naccent = \"roxo\"\n").unwrap();
        let config = load(&path);
        assert_eq!(config.language, Language::Auto);
        assert_eq!(config.accent, "roxo");
    }

    #[test]
    fn language_arrives_from_the_panel_as_json() {
        let mut value = serde_json::to_value(Config::default()).unwrap();
        assert_eq!(value["language"], "auto");
        value["language"] = "pt".into();
        assert_eq!(serde_json::from_value::<Config>(value).unwrap().language, Language::Pt);
    }

    #[test]
    fn old_config_moves_to_the_new_folder() {
        let old = temp_file("screen-taskbar/config.toml");
        let new = temp_file("taskbar/config.toml");
        fs::create_dir_all(old.parent().unwrap()).unwrap();
        fs::write(&old, "accent = \"laranja\"\n").unwrap();
        adopt_old_config(&old, &new);
        assert_eq!(load(&new).accent, "laranja");
    }

    #[test]
    fn existing_new_config_is_kept() {
        let old = temp_file("old/config.toml");
        let new = temp_file("new/config.toml");
        fs::create_dir_all(old.parent().unwrap()).unwrap();
        fs::create_dir_all(new.parent().unwrap()).unwrap();
        fs::write(&old, "accent = \"laranja\"\n").unwrap();
        fs::write(&new, "accent = \"verde\"\n").unwrap();
        adopt_old_config(&old, &new);
        assert_eq!(load(&new).accent, "verde");
    }

    #[test]
    fn config_lives_in_taskbar_folder() {
        assert!(config_path().ends_with("taskbar/config.toml"));
        assert!(!config_path().to_string_lossy().contains("screen"));
    }
}
