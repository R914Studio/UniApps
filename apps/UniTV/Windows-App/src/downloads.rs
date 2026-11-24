//! Movies and episodes saved on the PC to watch offline (the iPad app's
//! Downloads, for Windows). One download runs at a time, since providers
//! usually allow a single connection; a paused or dropped download continues
//! from where it stopped. Files go to Videos\UniTV, the list to
//! %APPDATA%\UNITV\downloads.json.

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Movie,
    Episode,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    Queued,
    Downloading,
    Paused,
    Done,
    Failed,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Item {
    /// Same as the watch-progress key: "m:<id>" or "e:<id>".
    pub id: String,
    pub kind: Kind,
    pub media_id: String,
    pub title: String,
    /// Movies: year and category. Episodes: the episode's own title.
    pub subtitle: String,
    pub image: String,
    #[serde(default)]
    pub series_id: String,
    #[serde(default)]
    pub series_title: String,
    #[serde(default)]
    pub season: u32,
    #[serde(default)]
    pub episode: u32,
    #[serde(default)]
    pub duration_secs: u64,
    pub remote_url: String,
    pub file_name: String,
    pub state: State,
    #[serde(default)]
    pub received: u64,
    #[serde(default)]
    pub total: u64,
    /// Unix time it was added.
    #[serde(default)]
    pub added: u64,
    #[serde(default)]
    pub error: String,
}

impl Item {
    pub fn fraction(&self) -> f32 {
        if self.total > 0 { (self.received as f64 / self.total as f64).min(1.0) as f32 } else { 0.0 }
    }

    pub fn path(&self) -> PathBuf {
        folder().join(&self.file_name)
    }

    fn part_path(&self) -> PathBuf {
        folder().join(format!("{}.part", self.file_name))
    }
}

/// What the app hands over to start a download.
pub struct NewItem {
    pub id: String,
    pub kind: Kind,
    pub media_id: String,
    pub title: String,
    pub subtitle: String,
    pub image: String,
    pub series_id: String,
    pub series_title: String,
    pub season: u32,
    pub episode: u32,
    pub duration_secs: u64,
    pub remote_url: String,
    pub ext: String,
}

const MAX_AUTO_TRIES: u32 = 5;

#[derive(Default)]
struct Shared {
    items: Vec<Item>,
    /// The download running now, and a request to stop it.
    active: Option<String>,
    stop_active: bool,
    /// Something plays online: nothing downloads meanwhile (one connection).
    online: bool,
    /// Paused because something plays online.
    held: HashSet<String>,
    /// Paused by the user: no automatic resuming.
    paused_by_user: HashSet<String>,
    /// Automatic tries so far, and when to try again.
    tries: HashMap<String, u32>,
    retry_at: HashMap<String, Instant>,
    dirty: bool,
}

pub struct Downloads {
    shared: Arc<Mutex<Shared>>,
}

/// Where downloaded videos are kept: Videos\UniTV.
pub fn folder() -> PathBuf {
    let home = std::env::var_os("USERPROFILE").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    home.join("Videos").join("UniTV")
}

fn list_file() -> PathBuf {
    std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(".")).join("UNITV").join("downloads.json")
}

fn now_unix() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// A file name Windows accepts: no reserved characters, not too long.
fn safe_name(s: &str) -> String {
    let cleaned: String = s
        .chars()
        .map(|c| if matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') || c.is_control() { ' ' } else { c })
        .collect();
    let cleaned = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    let cleaned: String = cleaned.chars().take(120).collect();
    let cleaned = cleaned.trim_end_matches(['.', ' ']).to_string();
    if cleaned.is_empty() { "video".into() } else { cleaned }
}

impl Downloads {
    pub fn new(ctx: &eframe::egui::Context) -> Self {
        let mut items: Vec<Item> = fs::read(list_file()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        // Downloads that were running when UniTV closed continue (they resume
        // from their .part file).
        for it in &mut items {
            if it.state == State::Downloading {
                it.state = State::Queued;
            }
        }
        let shared = Arc::new(Mutex::new(Shared { items, ..Default::default() }));
        let worker = shared.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || run(worker, ctx));
        Downloads { shared }
    }

    pub fn items(&self) -> Vec<Item> {
        self.shared.lock().unwrap().items.clone()
    }

    pub fn item(&self, id: &str) -> Option<Item> {
        self.shared.lock().unwrap().items.iter().find(|i| i.id == id).cloned()
    }

    /// Where a finished download is on the PC.
    pub fn local_path(&self, id: &str) -> Option<PathBuf> {
        self.item(id).filter(|i| i.state == State::Done).map(|i| i.path()).filter(|p| p.is_file())
    }

    pub fn start(&self, new: NewItem) {
        let ext = if new.ext.trim().is_empty() { "mp4".to_string() } else { new.ext.trim().to_string() };
        let base = match new.kind {
            Kind::Movie => safe_name(&new.title),
            Kind::Episode => safe_name(&format!("{} S{:02}E{:02} - {}", new.series_title, new.season, new.episode, new.title)),
        };
        let mut s = self.shared.lock().unwrap();
        // Two titles can be the same: keep file names apart.
        let taken = |name: &str| s.items.iter().any(|i| i.id != new.id && i.file_name.eq_ignore_ascii_case(name));
        let mut file_name = format!("{base}.{ext}");
        if taken(&file_name) || (folder().join(&file_name).exists() && !s.items.iter().any(|i| i.id == new.id)) {
            file_name = format!("{base} ({}).{ext}", new.media_id);
        }
        s.items.retain(|i| i.id != new.id);
        s.tries.remove(&new.id);
        s.retry_at.remove(&new.id);
        s.paused_by_user.remove(&new.id);
        s.items.push(Item {
            id: new.id,
            kind: new.kind,
            media_id: new.media_id,
            title: new.title,
            subtitle: new.subtitle,
            image: new.image,
            series_id: new.series_id,
            series_title: new.series_title,
            season: new.season,
            episode: new.episode,
            duration_secs: new.duration_secs,
            remote_url: new.remote_url,
            file_name,
            state: State::Queued,
            received: 0,
            total: 0,
            added: now_unix(),
            error: String::new(),
        });
        s.dirty = true;
    }

    /// Pauses a download, keeping what has been downloaded.
    pub fn pause(&self, id: &str) {
        let mut s = self.shared.lock().unwrap();
        s.paused_by_user.insert(id.to_string());
        if s.active.as_deref() == Some(id) {
            s.stop_active = true;
        }
        set(&mut s, id, |i| {
            if matches!(i.state, State::Queued | State::Downloading) {
                i.state = State::Paused;
                i.error.clear();
            }
        });
    }

    /// Continues a paused, stopped or failed download.
    pub fn resume(&self, id: &str) {
        let mut s = self.shared.lock().unwrap();
        s.paused_by_user.remove(id);
        s.held.remove(id);
        s.tries.remove(id);
        s.retry_at.remove(id);
        set(&mut s, id, |i| {
            if i.state != State::Done {
                i.state = State::Queued;
                i.error.clear();
            }
        });
    }

    /// Stops a download and forgets it (a finished one is deleted from the PC).
    pub fn delete(&self, id: &str) {
        let mut s = self.shared.lock().unwrap();
        if s.active.as_deref() == Some(id) {
            s.stop_active = true;
        }
        if let Some(item) = s.items.iter().find(|i| i.id == id).cloned() {
            let _ = fs::remove_file(item.path());
            let _ = fs::remove_file(item.part_path());
        }
        s.items.retain(|i| i.id != id);
        s.dirty = true;
    }

    pub fn delete_all(&self) {
        let ids: Vec<String> = self.shared.lock().unwrap().items.iter().map(|i| i.id.clone()).collect();
        for id in ids {
            self.delete(&id);
        }
    }

    /// Something started playing online (`true`) or stopped (`false`).
    /// Providers allow one connection, so downloads wait meanwhile.
    pub fn hold(&self, on: bool) {
        let mut s = self.shared.lock().unwrap();
        s.online = on;
        if on {
            let ids: Vec<String> = s
                .items
                .iter()
                .filter(|i| matches!(i.state, State::Queued | State::Downloading))
                .map(|i| i.id.clone())
                .collect();
            if ids.is_empty() {
                return;
            }
            if s.active.is_some() {
                s.stop_active = true;
            }
            for id in ids {
                s.held.insert(id.clone());
                set(&mut s, &id, |i| {
                    i.state = State::Paused;
                    i.error = "Paused while you watch (your provider allows one connection).".into();
                });
            }
        } else {
            let held: Vec<String> = s.held.drain().collect();
            for id in held {
                if !s.paused_by_user.contains(&id) {
                    set(&mut s, &id, |i| {
                        if i.state == State::Paused {
                            i.state = State::Queued;
                            i.error.clear();
                        }
                    });
                }
            }
        }
    }

    /// Bytes used by finished downloads.
    pub fn used_bytes(&self) -> u64 {
        self.shared.lock().unwrap().items.iter().filter(|i| i.state == State::Done).map(|i| i.total).sum()
    }
}

fn set(s: &mut Shared, id: &str, change: impl FnOnce(&mut Item)) {
    if let Some(i) = s.items.iter_mut().find(|i| i.id == id) {
        change(i);
        s.dirty = true;
    }
}

fn save(items: &[Item]) {
    let path = list_file();
    if let Some(dir) = path.parent() {
        let _ = fs::create_dir_all(dir);
    }
    if let Ok(json) = serde_json::to_vec_pretty(items) {
        let tmp = path.with_extension("json.tmp");
        if fs::write(&tmp, json).is_ok() {
            let _ = fs::rename(&tmp, &path);
        }
    }
}

/// Free space on the drive holding the downloads folder.
pub fn free_bytes() -> u64 {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    let dir = folder();
    let _ = fs::create_dir_all(&dir);
    let wide: Vec<u16> = dir.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
    let mut free = 0u64;
    let ok = unsafe { GetDiskFreeSpaceExW(wide.as_ptr(), &mut free, std::ptr::null_mut(), std::ptr::null_mut()) };
    if ok != 0 { free } else { 0 }
}

enum Outcome {
    Done(u64),
    /// Stopped by the app (pause, delete, playback).
    Stopped,
    /// Worth trying again later (provider limit, server error, dropped).
    Retry(String),
    Failed(String),
}

/// The download loop: one at a time, oldest first.
fn run(shared: Arc<Mutex<Shared>>, ctx: eframe::egui::Context) {
    loop {
        let next = {
            let mut s = shared.lock().unwrap();
            if s.dirty {
                s.dirty = false;
                save(&s.items);
                ctx.request_repaint();
            }
            // Automatic retries that are due.
            let due: Vec<String> = s.retry_at.iter().filter(|(_, t)| Instant::now() >= **t).map(|(id, _)| id.clone()).collect();
            for id in due {
                s.retry_at.remove(&id);
                if !s.paused_by_user.contains(&id) && !s.held.contains(&id) {
                    set(&mut s, &id, |i| {
                        if matches!(i.state, State::Paused | State::Failed) {
                            i.state = State::Queued;
                        }
                    });
                }
            }
            let next = if s.online { None } else { s.items.iter().filter(|i| i.state == State::Queued).min_by_key(|i| i.added).cloned() };
            if let Some(item) = &next {
                s.active = Some(item.id.clone());
                s.stop_active = false;
                let id = item.id.clone();
                set(&mut s, &id, |i| {
                    i.state = State::Downloading;
                    i.error.clear();
                });
            }
            next
        };
        let Some(item) = next else {
            std::thread::sleep(Duration::from_millis(400));
            continue;
        };
        let outcome = download(&shared, &item, &ctx);
        let mut s = shared.lock().unwrap();
        s.active = None;
        s.stop_active = false;
        let id = item.id.clone();
        if !s.items.iter().any(|i| i.id == id) {
            continue; // deleted meanwhile
        }
        match outcome {
            Outcome::Done(size) => {
                s.tries.remove(&id);
                set(&mut s, &id, |i| {
                    i.state = State::Done;
                    i.received = size;
                    i.total = size;
                    i.error.clear();
                });
            }
            Outcome::Stopped => {
                set(&mut s, &id, |i| {
                    if i.state == State::Downloading {
                        i.state = State::Paused;
                    }
                });
            }
            Outcome::Retry(reason) => {
                let tries = *s.tries.get(&id).unwrap_or(&0);
                if tries >= MAX_AUTO_TRIES {
                    set(&mut s, &id, |i| {
                        i.state = State::Failed;
                        i.error = format!("{reason} Gave up after {tries} tries.");
                    });
                } else {
                    s.tries.insert(id.clone(), tries + 1);
                    let wait = 30u64 << tries;
                    s.retry_at.insert(id.clone(), Instant::now() + Duration::from_secs(wait));
                    let when = if wait < 60 { format!("{wait} s") } else { format!("{} min", wait / 60) };
                    set(&mut s, &id, |i| {
                        i.state = State::Paused;
                        i.error = format!("{reason} Trying again in {when}…");
                    });
                }
            }
            Outcome::Failed(reason) => {
                set(&mut s, &id, |i| {
                    i.state = State::Failed;
                    i.error = reason;
                });
            }
        }
        ctx.request_repaint();
    }
}

fn download(shared: &Arc<Mutex<Shared>>, item: &Item, ctx: &eframe::egui::Context) -> Outcome {
    if let Err(e) = fs::create_dir_all(folder()) {
        return Outcome::Failed(format!("Could not create {}: {e}", folder().display()));
    }
    let part = item.part_path();
    let have = fs::metadata(&part).map_or(0, |m| m.len());
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(20))
        .timeout_read(Duration::from_secs(60))
        .user_agent("UNITV/0.2")
        .build();
    let mut req = agent.get(&item.remote_url);
    if have > 0 {
        req = req.set("Range", &format!("bytes={have}-"));
    }
    let resp = match req.call() {
        Ok(r) => r,
        Err(ureq::Error::Status(416, _)) if have > 0 => {
            // Asked past the end: the .part file is already complete.
            return finish(item, have);
        }
        Err(ureq::Error::Status(code, _)) => {
            let reason = if code == 509 { "The provider's limit was reached (509).".to_string() } else { format!("The server answered {code}.") };
            return if code == 509 || code == 429 || code >= 500 { Outcome::Retry(reason) } else { Outcome::Failed(reason) };
        }
        Err(e) => return Outcome::Retry(format!("Stopped: {e}.")),
    };
    let resumed = resp.status() == 206;
    let offset = if resumed { have } else { 0 };
    let length: u64 = resp.header("Content-Length").and_then(|v| v.parse().ok()).unwrap_or(0);
    let total = if length > 0 { offset + length } else { 0 };
    let file = OpenOptions::new().create(true).write(true).append(resumed).truncate(!resumed).open(&part);
    let mut file = match file {
        Ok(f) => f,
        Err(e) => return Outcome::Failed(format!("Could not save: {e}")),
    };
    {
        let mut s = shared.lock().unwrap();
        set(&mut s, &item.id, |i| {
            i.received = offset;
            i.total = total;
        });
    }
    let mut reader = resp.into_reader();
    let mut buf = vec![0u8; 1 << 16];
    let mut got = offset;
    let mut last_shown = Instant::now();
    loop {
        if shared.lock().unwrap().stop_active {
            return Outcome::Stopped;
        }
        let n = match reader.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) => return Outcome::Retry(format!("Stopped: {e}.")),
        };
        if let Err(e) = file.write_all(&buf[..n]) {
            return Outcome::Failed(format!("Could not save: {e}"));
        }
        got += n as u64;
        if last_shown.elapsed() > Duration::from_millis(300) {
            last_shown = Instant::now();
            let mut s = shared.lock().unwrap();
            if let Some(i) = s.items.iter_mut().find(|i| i.id == item.id) {
                i.received = got;
            }
            drop(s);
            ctx.request_repaint();
        }
    }
    drop(file);
    if total > 0 && got < total {
        return Outcome::Retry("The connection dropped.".into());
    }
    // Providers answer refused requests with a small error page.
    if got < 1_000_000 {
        let _ = fs::remove_file(&part);
        return Outcome::Retry("The server sent no video.".into());
    }
    finish(item, got)
}

fn finish(item: &Item, size: u64) -> Outcome {
    let dest = item.path();
    let _ = fs::remove_file(&dest);
    match fs::rename(item.part_path(), &dest) {
        Ok(()) => Outcome::Done(size),
        Err(e) => Outcome::Failed(format!("Could not save: {e}")),
    }
}

/// "1.4 GB", "820 MB".
pub fn format_bytes(n: u64) -> String {
    let units = ["B", "KB", "MB", "GB", "TB"];
    let (mut v, mut i) = (n as f64, 0);
    while v >= 1000.0 && i < units.len() - 1 {
        v /= 1000.0;
        i += 1;
    }
    if i <= 1 || v >= 100.0 { format!("{v:.0} {}", units[i]) } else { format!("{v:.1} {}", units[i]) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_names_are_safe() {
        assert_eq!(safe_name("Who? What: \"Why\"/How*"), "Who What Why How");
        assert_eq!(safe_name("  ..  "), "video");
        assert_eq!(safe_name("Movie (2024)."), "Movie (2024)");
    }

    #[test]
    fn sizes_read_nicely() {
        assert_eq!(format_bytes(820_000_000), "820 MB");
        assert_eq!(format_bytes(1_400_000_000), "1.4 GB");
        assert_eq!(format_bytes(512), "512 B");
    }
}
