//! What the viewer keeps between runs besides settings: favourite movies
//! and series, and how far each movie and episode was watched.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

/// Watched this much (of the duration) or more counts as finished.
pub const FINISHED: f64 = 0.94;
/// Less than this many seconds in doesn't count as started.
const STARTED_SECS: f64 = 60.0;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Progress {
    pub pos: f64,
    pub dur: f64,
    /// When it was last watched (Unix seconds).
    pub at: i64,
    pub title: String,
    /// Wide picture for the Continue watching row (backdrop, else poster).
    #[serde(default)]
    pub image: String,
    /// Episodes: the series they belong to.
    #[serde(default)]
    pub series: String,
}

impl Progress {
    pub fn fraction(&self) -> f32 {
        if self.dur > 0.0 {
            (self.pos / self.dur).clamp(0.0, 1.0) as f32
        } else {
            0.0
        }
    }

    pub fn finished(&self) -> bool {
        self.dur > 0.0 && self.pos >= self.dur * FINISHED
    }

    /// Started and not finished: worth resuming.
    pub fn resumable(&self) -> bool {
        self.pos >= STARTED_SECS && !self.finished()
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Library {
    pub fav_movies: Vec<String>,
    pub fav_series: Vec<String>,
    /// By `movie_key` / `episode_key`.
    pub progress: HashMap<String, Progress>,
    /// Series id -> the episode id watched most recently.
    pub last_episode: HashMap<String, String>,
}

pub fn movie_key(id: &str) -> String {
    format!("m:{id}")
}

pub fn episode_key(id: &str) -> String {
    format!("e:{id}")
}

impl Library {
    fn path() -> PathBuf {
        std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."))
            .join("UNITV")
            .join("library.json")
    }

    pub fn load() -> Self {
        std::fs::read_to_string(Self::path())
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) -> Result<(), String> {
        let path = Self::path();
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let json = serde_json::to_string(self).map_err(|e| e.to_string())?;
        std::fs::write(&path, json).map_err(|e| e.to_string())
    }

    pub fn is_fav_movie(&self, id: &str) -> bool {
        self.fav_movies.iter().any(|f| f == id)
    }

    pub fn is_fav_series(&self, id: &str) -> bool {
        self.fav_series.iter().any(|f| f == id)
    }

    pub fn toggle_fav_movie(&mut self, id: &str) {
        toggle(&mut self.fav_movies, id);
    }

    pub fn toggle_fav_series(&mut self, id: &str) {
        toggle(&mut self.fav_series, id);
    }

    pub fn get(&self, key: &str) -> Option<&Progress> {
        self.progress.get(key)
    }

    /// Movies started and not finished, most recent first.
    pub fn continue_movies(&self) -> Vec<(&str, &Progress)> {
        let mut list: Vec<(&str, &Progress)> = self
            .progress
            .iter()
            .filter(|(k, p)| k.starts_with("m:") && p.resumable())
            .map(|(k, p)| (&k[2..], p))
            .collect();
        list.sort_by_key(|(_, p)| std::cmp::Reverse(p.at));
        list
    }

    /// Series whose last-watched episode is started and not finished: series
    /// id, episode id and its progress, most recent first.
    pub fn continue_series(&self) -> Vec<(&str, &str, &Progress)> {
        let mut list: Vec<(&str, &str, &Progress)> = self
            .last_episode
            .iter()
            .filter_map(|(s, e)| self.progress.get(&episode_key(e)).filter(|p| p.resumable()).map(|p| (s.as_str(), e.as_str(), p)))
            .collect();
        list.sort_by_key(|(_, _, p)| std::cmp::Reverse(p.at));
        list
    }
}

fn toggle(list: &mut Vec<String>, id: &str) {
    match list.iter().position(|f| f == id) {
        Some(i) => {
            list.remove(i);
        }
        None => list.push(id.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn prog(pos: f64, at: i64) -> Progress {
        Progress { pos, dur: 2400.0, at, title: "Show · S1 E1".into(), ..Default::default() }
    }

    #[test]
    fn continue_series_lists_unfinished_newest_first() {
        let mut lib = Library::default();
        lib.last_episode.insert("a".into(), "1".into());
        lib.last_episode.insert("b".into(), "2".into());
        lib.last_episode.insert("c".into(), "3".into());
        lib.progress.insert(episode_key("1"), prog(600.0, 10));
        lib.progress.insert(episode_key("2"), prog(900.0, 20));
        lib.progress.insert(episode_key("3"), prog(2400.0, 30)); // finished
        let list: Vec<&str> = lib.continue_series().iter().map(|(s, _, _)| *s).collect();
        assert_eq!(list, vec!["b", "a"]);
        lib.last_episode.remove("b");
        assert_eq!(lib.continue_series().len(), 1);
    }
}
