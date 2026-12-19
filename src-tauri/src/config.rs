use serde::{Deserialize, Serialize};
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
    pub notifications: bool,
    pub autostart: bool,
    pub show: Show,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Show {
    pub orca: bool,
    pub t3: bool,
    pub screen: bool,
    pub system: bool,
    pub media: bool,
}

impl Default for Show {
    fn default() -> Self {
        Self { orca: true, t3: true, screen: true, system: true, media: true }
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
            notifications: true,
            autostart: true,
            show: Show::default(),
        }
    }
}

pub fn config_path() -> PathBuf {
    let base = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    base.join("screen-taskbar").join("config.toml")
}

pub fn load(path: &Path) -> Config {
    match std::fs::read_to_string(path) {
        Ok(text) => toml::from_str(&text).unwrap_or_default(),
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
        assert_eq!(config.show, Show { orca: true, t3: true, screen: true, system: true, media: true });
        assert!(config.notifications);
        assert!(config.autostart);
    }

    #[test]
    fn partial_show_keeps_others() {
        let path = temp_file("config.toml");
        fs::write(&path, "[show]\nmedia = false\n").unwrap();
        let config = load(&path);
        assert_eq!(config.show, Show { orca: true, t3: true, screen: true, system: true, media: false });
        assert!(config.notifications);
    }

    #[test]
    fn save_round_trips() {
        let path = temp_file("config.toml");
        let mut config = Config::default();
        config.show.orca = false;
        config.notifications = false;
        save(&path, &config).unwrap();
        assert_eq!(load(&path), config);
    }
}
