//! User settings, stored as a small readable TOML file:
//! `uniview.toml` next to the exe (portable mode) if that file exists,
//! otherwise `%APPDATA%\UniView\settings.toml`.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, PartialEq)]
#[serde(default)]
pub struct Settings {
    /// Ask before moving a file to the Recycle Bin.
    pub confirm_delete: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self { confirm_delete: true }
    }
}

fn path() -> Option<PathBuf> {
    if let Some(portable) = std::env::current_exe().ok().and_then(|e| Some(e.parent()?.join("uniview.toml")))
        && portable.is_file()
    {
        return Some(portable);
    }
    let appdata = std::env::var_os("APPDATA")?;
    Some(PathBuf::from(appdata).join("UniView").join("settings.toml"))
}

impl Settings {
    pub fn load() -> Self {
        path()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|s| toml::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) {
        let Some(path) = path() else { return };
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Ok(text) = toml::to_string_pretty(self) {
            let _ = std::fs::write(path, text);
        }
    }
}
