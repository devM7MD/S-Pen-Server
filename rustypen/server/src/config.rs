use crate::mapping::MappingConfig;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Serialize, Deserialize, Clone, Copy)]
pub struct Config {
    pub mapping: MappingConfig,
    #[serde(default)]
    pub smoothing: SmoothingConfig,
}

#[derive(Debug, Serialize, Deserialize, Clone, Copy)]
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

impl Default for Config {
    fn default() -> Self {
        Self {
            mapping: MappingConfig::default(),
            smoothing: SmoothingConfig::default(),
        }
    }
}

pub fn default_config_path() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        std::env::var_os("APPDATA")
            .map(|appdata| PathBuf::from(appdata).join("RustyPen").join("config.toml"))
    }
    #[cfg(not(windows))]
    {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(PathBuf::from))
            .map(|base| base.join(".config").join("RustyPen").join("config.toml"))
    }
}

pub fn load(path: Option<&Path>) -> Result<Config> {
    let path = match path {
        Some(path) => path.to_path_buf(),
        None => match default_config_path() {
            Some(path) => path,
            None => return Ok(Config::default()),
        },
    };

    if !path.exists() {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).ok();
        }
        save(&path, &Config::default())?;
        return Ok(Config::default());
    }

    let text = std::fs::read_to_string(&path)
        .with_context(|| format!("failed to read config {}", path.display()))?;
    let config: Config = toml::from_str(&text)
        .with_context(|| format!("failed to parse config {}", path.display()))?;
    validate(&config)?;
    Ok(config)
}

fn validate(config: &Config) -> Result<()> {
    anyhow::ensure!(
        config.smoothing.min_cutoff.is_finite() && config.smoothing.min_cutoff > 0.0,
        "smoothing.min_cutoff must be a positive finite number"
    );
    anyhow::ensure!(
        config.smoothing.beta.is_finite() && config.smoothing.beta >= 0.0,
        "smoothing.beta must be a non-negative finite number"
    );
    Ok(())
}

pub fn save(path: &Path, config: &Config) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let text = toml::to_string_pretty(config)?;
    std::fs::write(path, text).with_context(|| format!("failed to write config {}", path.display()))
}
