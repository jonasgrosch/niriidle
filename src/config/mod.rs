mod knuffel_cfg;

pub use knuffel_cfg::{General, Listener, RootConfig, InhibitMode};

use std::path::PathBuf;

pub fn default_config_path() -> Option<PathBuf> {
    if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
        let p = PathBuf::from(xdg).join("niriidle").join("config.kdl");
        return Some(p);
    }
    if let Ok(home) = std::env::var("HOME") {
        let p = PathBuf::from(home).join(".config").join("niriidle").join("config.kdl");
        return Some(p);
    }
    None
}

pub fn load_config(path: Option<&str>) -> anyhow::Result<RootConfig> {
    let path = match path {
        Some(p) => std::path::PathBuf::from(p),
        None => default_config_path().ok_or_else(|| anyhow::anyhow!("no default config path"))?,
    };
    knuffel_cfg::load_from_file(&path)
}


