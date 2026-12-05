use std::env;
#[cfg(unix)]
use std::ffi::OsStr;
use std::fs;
use std::io::ErrorKind;
use std::path::PathBuf;

use serde::Deserialize;

use crate::error::FF2MpvError;

#[derive(Deserialize)]
#[serde(default)]
pub struct Config {
    pub player_command: String,
    pub player_args: Vec<String>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            player_command: "mpv".to_owned(),
            player_args: vec![String::from("--no-terminal"), String::from("--")],
        }
    }
}

impl Config {
    const CONFIG_FILENAME: &str = "ff2mpv-rust.json";

    #[must_use]
    pub fn build() -> Self {
        match Config::parse_config_file() {
            Ok(config) => config,

            Err(FF2MpvError::NoConfig) => {
                eprintln!("Config not found, using defaults");
                Config::default()
            }

            Err(e) => {
                eprintln!("Error occured while parsing config, using defaults");
                eprintln!("{e}");

                Config::default()
            }
        }
    }

    pub fn parse_config_file() -> Result<Self, FF2MpvError> {
        Self::parse_config_files(&Self::get_config_locations())
    }

    fn parse_config_files(paths: &[PathBuf]) -> Result<Self, FF2MpvError> {
        for path in paths {
            match fs::read_to_string(path) {
                Ok(string) => return Ok(serde_json::from_str(&string)?),
                Err(e) if e.kind() == ErrorKind::NotFound => {}
                Err(e) => return Err(FF2MpvError::IOError(e)),
            }
        }

        Err(FF2MpvError::NoConfig)
    }

    #[cfg(unix)]
    fn get_config_locations() -> Vec<PathBuf> {
        Self::config_locations_from(
            env::var_os("XDG_CONFIG_HOME").as_deref(),
            env::var_os("HOME").as_deref(),
        )
    }

    #[cfg(unix)]
    fn config_locations_from(xdg: Option<&OsStr>, home: Option<&OsStr>) -> Vec<PathBuf> {
        let mut dirs = Vec::new();

        if let Some(xdg) = xdg.filter(|s| !s.is_empty()) {
            dirs.push(PathBuf::from(xdg));
        }
        if let Some(home) = home.filter(|s| !s.is_empty()) {
            let home = PathBuf::from(home);
            #[cfg(target_os = "macos")]
            dirs.push(home.join("Library/Application Support"));
            dirs.push(home.join(".config"));
        }
        dirs.push(PathBuf::from("/etc"));

        dirs.into_iter()
            .map(|dir| dir.join(Self::CONFIG_FILENAME))
            .collect()
    }

    #[cfg(windows)]
    fn get_config_locations() -> Vec<PathBuf> {
        env::var_os("APPDATA")
            .filter(|s| !s.is_empty())
            .map(|appdata| PathBuf::from(appdata).join(Self::CONFIG_FILENAME))
            .into_iter()
            .collect()
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn config_locations_follow_platform_order() {
        let paths =
            Config::config_locations_from(Some(OsStr::new("/xdg")), Some(OsStr::new("/home/u")));
        let expected = if cfg!(target_os = "macos") {
            vec![
                PathBuf::from("/xdg/ff2mpv-rust.json"),
                PathBuf::from("/home/u/Library/Application Support/ff2mpv-rust.json"),
                PathBuf::from("/home/u/.config/ff2mpv-rust.json"),
                PathBuf::from("/etc/ff2mpv-rust.json"),
            ]
        } else {
            vec![
                PathBuf::from("/xdg/ff2mpv-rust.json"),
                PathBuf::from("/home/u/.config/ff2mpv-rust.json"),
                PathBuf::from("/etc/ff2mpv-rust.json"),
            ]
        };

        assert_eq!(paths, expected);
    }

    #[test]
    fn config_locations_ignore_empty_env_vars() {
        let paths = Config::config_locations_from(Some(OsStr::new("")), None);
        assert_eq!(paths, vec![PathBuf::from("/etc/ff2mpv-rust.json")]);
    }

    #[test]
    fn parse_config_files_falls_back_to_next_existing_file() {
        let dir = env::temp_dir().join(format!("ff2mpv-rust-test-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let missing = dir.join("missing.json");
        let existing = dir.join("ff2mpv-rust.json");
        fs::write(&existing, r#"{"player_command": "iina"}"#).unwrap();

        let Ok(config) = Config::parse_config_files(&[missing, existing]) else {
            panic!("expected fallback config to parse");
        };
        assert_eq!(config.player_command, "iina");
        assert_eq!(config.player_args, vec!["--no-terminal", "--"]);

        let _ = fs::remove_dir_all(dir);
    }
}
