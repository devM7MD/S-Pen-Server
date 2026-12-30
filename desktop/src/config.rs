//! Desktop-side mirror of the server's config types.
//!
//! The server crate is a binary, so these structs are duplicated here
//! (fields + serde shapes kept in sync with `server/src/config.rs` and
//! `server/src/mapping.rs`). The app only *edits and saves* the TOML file;
//! it never injects input itself.

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub port: u16,
    pub mapping: MappingConfig,
    pub smoothing: SmoothingConfig,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            port: 47474,
            mapping: MappingConfig::default(),
            smoothing: SmoothingConfig::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct MappingConfig {
    pub desktop_x: i32,
    pub desktop_y: i32,
    pub desktop_w: u32,
    pub desktop_h: u32,
    pub preserve_aspect: bool,
}

impl Default for MappingConfig {
    fn default() -> Self {
        Self {
            desktop_x: 0,
            desktop_y: 0,
            desktop_w: 1920,
            desktop_h: 1080,
            preserve_aspect: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct SmoothingConfig {
    pub enabled: bool,
    pub min_cutoff: f64,
    pub beta: f64,
}

impl Default for SmoothingConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            min_cutoff: 15.0,
            beta: 0.0005,
        }
    }
}

/// Same default path as the server: `%APPDATA%\RustyPen\config.toml` or
/// `$XDG_CONFIG_HOME/RustyPen/config.toml` / `~/.config/RustyPen/config.toml`.
pub fn default_config_path() -> PathBuf {
    if cfg!(windows) {
        if let Ok(appdata) = std::env::var("APPDATA") {
            return Path::new(&appdata).join("RustyPen").join("config.toml");
        }
    }
    let base = std::env::var("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| {
            std::env::var("HOME")
                .map(PathBuf::from)
                .unwrap_or_else(|_| PathBuf::from("."))
        });
    base.join(".config").join("RustyPen").join("config.toml")
}

/// Load the config, falling back to defaults if missing/unreadable.
pub fn load(path: &Path) -> Config {
    fs::read_to_string(path)
        .ok()
        .and_then(|s| toml::from_str::<Config>(&s).ok())
        .unwrap_or_default()
}

/// Save (creating parent dirs). Returns a human-readable error.
pub fn save(path: &Path, config: &Config) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    let text = toml::to_string_pretty(config).map_err(|e| e.to_string())?;
    fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))
}