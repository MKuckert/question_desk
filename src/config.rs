//! The user's settings: `config.toml` in `~/.config/question-desk/` (Windows: `%APPDATA%`).

use std::{
    io::ErrorKind,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use crate::{
    desk::StorageSettings,
    server::{DEFAULT_HOST, DEFAULT_PORT, ServerSettings},
    store,
};

pub const DEFAULT_RETENTION_DAYS: u32 = 90;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub host: String,
    pub port: u16,
    /// If set, clients must send `Authorization: Bearer <token>`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bearer_token: Option<String>,
    /// Days after which finished rounds are deleted; `0` keeps them forever.
    pub retention_days: u32,
    /// Where rounds are stored; the XDG data dir if unset. May start with `~/`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data_dir: Option<PathBuf>,
    pub persistence: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            host: DEFAULT_HOST.to_owned(),
            port: DEFAULT_PORT,
            bearer_token: None,
            retention_days: DEFAULT_RETENTION_DAYS,
            data_dir: None,
            persistence: true,
        }
    }
}

impl Config {
    /// The directory rounds are stored in: `data_dir` with `~` expanded, else the default.
    pub fn data_dir(&self) -> Option<PathBuf> {
        let Some(dir) = &self.data_dir else {
            return store::default_data_dir();
        };
        match dir.strip_prefix("~") {
            Ok(rest) => directories::BaseDirs::new().map(|d| d.home_dir().join(rest)),
            Err(_) => Some(dir.clone()),
        }
    }

    pub fn storage(&self) -> StorageSettings {
        StorageSettings {
            persistence: self.persistence,
            data_dir: self.data_dir(),
        }
    }

    pub fn server_settings(&self) -> ServerSettings {
        ServerSettings {
            host: self.host.clone(),
            port: self.port,
            bearer_token: self.bearer_token.clone(),
            ..ServerSettings::default()
        }
    }
}

/// `~/.config/question-desk/config.toml` on macOS and Linux (under `$XDG_CONFIG_HOME` if
/// set), `%APPDATA%\question-desk\config\config.toml` on Windows.
pub fn path() -> Option<PathBuf> {
    if cfg!(windows) {
        return directories::ProjectDirs::from("", "", "question-desk")
            .map(|d| d.config_dir().join("config.toml"));
    }
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| directories::BaseDirs::new().map(|d| d.home_dir().join(".config")))?;
    Some(base.join("question-desk").join("config.toml"))
}

/// Loads the config file, creating it with a fresh token when it does not exist.
pub fn load() -> Result<Config, String> {
    match path() {
        Some(path) => load_or_create(&path),
        None => {
            log::warn!("no home directory: the access token changes with every start");
            with_new_token()
        }
    }
}

/// Loads the config file at `path`. If there is none, creates it with a fresh token; if that
/// fails, the token is valid for this run only. An existing file is never written.
pub fn load_or_create(path: &Path) -> Result<Config, String> {
    match std::fs::symlink_metadata(path) {
        Err(e) if e.kind() == ErrorKind::NotFound => {
            let config = with_new_token()?;
            match save_to(path, &config) {
                Ok(()) => log::info!("created {} with an access token", path.display()),
                Err(e) => {
                    log::warn!("the access token is not saved and changes at the next start: {e}")
                }
            }
            Ok(config)
        }
        Ok(meta) if meta.is_symlink() && !path.exists() => Err(format!(
            "{}: the symlink points to a file that cannot be reached",
            path.display()
        )),
        _ => load_from(path),
    }
}

fn with_new_token() -> Result<Config, String> {
    let mut bytes = [0; 32];
    getrandom::fill(&mut bytes).map_err(|e| format!("cannot create an access token: {e}"))?;
    Ok(Config {
        bearer_token: Some(bytes.iter().map(|b| format!("{b:02x}")).collect()),
        ..Config::default()
    })
}

/// Where rounds are stored after loading the config: an unreadable one counts as the defaults.
pub fn storage_of(loaded: &Result<Config, String>) -> StorageSettings {
    loaded.clone().unwrap_or_default().storage()
}

/// Loads the config file at `path`; defaults when it does not exist.
pub fn load_from(path: &Path) -> Result<Config, String> {
    match std::fs::read_to_string(path) {
        Ok(text) => parse(&text).map_err(|e| format!("{}: {e}", path.display())),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(Config::default()),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

/// Writes `config` to `path`; only the owner may read it, as it may hold the token.
pub fn save_to(path: &Path, config: &Config) -> Result<(), String> {
    write(path, config).map_err(|e| format!("{}: {e}", path.display()))
}

fn write(path: &Path, config: &Config) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let text = toml::to_string(config).expect("config serializes");
    store::write_private_atomically(path, &path.with_extension("toml.tmp"), text.as_bytes())
}

pub fn parse(text: &str) -> Result<Config, String> {
    let config: Config = toml::from_str(text).map_err(|e| message_without_token(&e, text))?;
    validate(&config)?;
    Ok(config)
}

/// `toml`'s own `Display` quotes the line, and its message can hold the value: neither may
/// show the token.
fn message_without_token(error: &toml::de::Error, text: &str) -> String {
    let start = error.span().map_or(0, |span| span.start);
    let line_start = text[..start].rfind('\n').map_or(0, |newline| newline + 1);
    let number = text[..start].matches('\n').count() + 1;
    let line = text[line_start..].lines().next().unwrap_or("");
    let first_word = line
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '-'))
        .find(|word| !word.is_empty());
    let message = if first_word == Some("bearer_token") {
        "`bearer_token` must be set once, as a string in quotes"
    } else {
        error.message()
    };
    format!("line {number}: {message}")
}

pub fn validate(config: &Config) -> Result<(), String> {
    if config.host.trim().is_empty() {
        return Err("`host` must not be empty".into());
    }
    if config.port == 0 {
        return Err("`port` must be between 1 and 65535".into());
    }
    if let Some(dir) = &config.data_dir
        && !(dir.is_absolute() || dir.starts_with("~"))
    {
        return Err(
            "`data_dir` must be an absolute path or start with `~/`; remove it for the default"
                .into(),
        );
    }
    if let Some(token) = &config.bearer_token {
        if token.trim().is_empty() {
            return Err("`bearer_token` must not be empty; remove it to disable the token".into());
        }
        if token.chars().any(|c| c.is_whitespace() || c.is_control()) {
            return Err("`bearer_token` must not contain spaces or control characters".into());
        }
    }
    Ok(())
}
