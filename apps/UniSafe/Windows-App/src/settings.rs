//! What UniSafe remembers between starts, in %APPDATA%\UniSafe\settings.json:
//! where the safe file is, and the wait after wrong passwords. Nothing here
//! says anything about what is in the safe or how many safes there are.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

#[derive(Serialize, Deserialize, Default, Clone)]
pub struct Settings {
    pub safe_path: Option<PathBuf>,
    /// Wrong passwords in a row.
    #[serde(default)]
    pub wrong_tries: u32,
    /// Unix seconds before which no password is tried.
    #[serde(default)]
    pub wait_until: u64,
    /// Don't warn about files still open in other programs when closing.
    #[serde(default)]
    pub skip_open_files_warning: bool,
}

pub fn dir() -> PathBuf {
    std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("UniSafe")
}

fn file() -> PathBuf {
    dir().join("settings.json")
}

pub fn unix_now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Seconds to wait after `tries` wrong passwords in a row.
fn wait_after(tries: u32) -> u64 {
    match tries {
        0..=2 => 0,
        3 => 5,
        4 => 30,
        _ => 300,
    }
}

impl Settings {
    pub fn load() -> Self {
        std::fs::read(file()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    pub fn save(&self) {
        let _ = std::fs::create_dir_all(dir());
        if let Ok(json) = serde_json::to_vec_pretty(self) {
            let _ = std::fs::write(file(), json);
        }
    }

    /// After 3 wrong passwords in a row: wait 5 s, then 30 s, then 5 min.
    pub fn note_wrong(&mut self) {
        self.wrong_tries += 1;
        self.wait_until = unix_now() + wait_after(self.wrong_tries);
        self.save();
    }

    pub fn note_right(&mut self) {
        self.wrong_tries = 0;
        self.wait_until = 0;
        self.save();
    }

    /// How long until the next password may be tried.
    pub fn wait_left(&self) -> Duration {
        Duration::from_secs(self.wait_until.saturating_sub(unix_now()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waits_grow_after_three_wrong_tries() {
        let waits: Vec<u64> = (1..=6).map(wait_after).collect();
        assert_eq!(waits, [0, 0, 5, 30, 300, 300]);
    }
}
