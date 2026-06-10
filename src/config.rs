use std::path::PathBuf;

use anyhow::{Context, Result};
use serde::Deserialize;

pub const DEFAULT_MODEL: &str = "gemini-flash-latest";

#[derive(Deserialize)]
pub struct Config {
    pub api_key: String,
    #[serde(default = "default_model")]
    pub model: String,
}

fn default_model() -> String {
    DEFAULT_MODEL.to_owned()
}

pub fn config_path() -> Option<PathBuf> {
    directories::ProjectDirs::from("", "", "pixies")
        .map(|dirs| dirs.config_dir().join("config.toml"))
}

/// Loads the config file, returning `Ok(None)` when it does not exist yet.
pub fn load() -> Result<Option<Config>> {
    let Some(path) = config_path() else {
        return Ok(None);
    };
    if !path.exists() {
        return Ok(None);
    }
    let raw = std::fs::read_to_string(&path)
        .with_context(|| format!("lecture impossible : {}", path.display()))?;
    let config: Config =
        toml::from_str(&raw).with_context(|| format!("TOML invalide : {}", path.display()))?;
    Ok(Some(config))
}
