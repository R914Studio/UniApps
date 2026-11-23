//! The three helper programs UniDown can't do without, kept in
//! %LOCALAPPDATA%\UniDown\tools and downloaded on first start:
//!
//! - yt-dlp: reads videos from YouTube, TikTok, Instagram, Facebook, …
//! - gallery-dl: reads image posts and carousels
//! - ffmpeg: joins separate video and audio streams
//!
//! They're written in other languages, but there is no Rust replacement that
//! keeps up with the platforms, which change their sites all the time. The
//! web version updates them on every start; this app does it once a day.

use crate::http;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime};

const YTDLP_URL: &str = "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp.exe";
const GALLERYDL_URL: &str = "https://github.com/gdl-org/builds/releases/latest/download/gallery-dl_windows.exe";
/// ffmpeg comes from the imageio-ffmpeg package, the same one the web version uses.
const FFMPEG_INDEX: &str = "https://pypi.org/pypi/imageio-ffmpeg/json";
const UPDATE_EVERY: Duration = Duration::from_secs(24 * 3600);

#[derive(Clone)]
pub struct Tools {
    pub dir: PathBuf,
}

impl Tools {
    pub fn new() -> Self {
        let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
        Tools { dir: base.join("UniDown").join("tools") }
    }

    pub fn ytdlp(&self) -> PathBuf {
        self.dir.join("yt-dlp.exe")
    }

    pub fn gallerydl(&self) -> PathBuf {
        self.dir.join("gallery-dl.exe")
    }

    pub fn ffmpeg(&self) -> PathBuf {
        self.dir.join("ffmpeg.exe")
    }

    pub fn has_ffmpeg(&self) -> bool {
        self.ffmpeg().exists()
    }

    /// Downloads whatever is missing, then refreshes yt-dlp and gallery-dl if
    /// they're more than a day old. `status` gets short progress messages.
    pub fn prepare(&self, status: &dyn Fn(String)) -> Result<(), String> {
        fs::create_dir_all(&self.dir).map_err(|e| format!("Couldn't create {}: {e}", self.dir.display()))?;
        self.copy_bundled(status);
        let missing = !self.ytdlp().exists() || !self.gallerydl().exists() || !self.ffmpeg().exists();
        if !self.ytdlp().exists() {
            fetch(YTDLP_URL, &self.ytdlp(), "yt-dlp", status)?;
        }
        if !self.gallerydl().exists() {
            fetch(GALLERYDL_URL, &self.gallerydl(), "gallery-dl", status)?;
        }
        if !self.ffmpeg().exists() {
            self.fetch_ffmpeg(status)?;
        }
        if missing {
            return Ok(());
        }
        // Updates are best effort: an old copy still works for most links.
        if is_old(&self.ytdlp()) {
            status("Updating yt-dlp…".into());
            let ok = command(&self.ytdlp()).arg("-U").output().is_ok_and(|o| o.status.success());
            if ok {
                touch(&self.ytdlp());
            }
        }
        if is_old(&self.gallerydl()) {
            let _ = fetch(GALLERYDL_URL, &self.gallerydl(), "gallery-dl", status);
        }
        Ok(())
    }

    /// The installer puts copies of the tools next to the exe (`tools\`). They
    /// are copied here on first start, so they can be updated without admin
    /// rights and UniDown works straight away, even offline.
    fn copy_bundled(&self, status: &dyn Fn(String)) {
        let Some(bundled) = std::env::current_exe().ok().and_then(|exe| exe.parent().map(|d| d.join("tools"))) else { return };
        for name in ["yt-dlp.exe", "gallery-dl.exe", "ffmpeg.exe"] {
            let (from, to) = (bundled.join(name), self.dir.join(name));
            if to.exists() || !from.exists() {
                continue;
            }
            status(format!("Setting up {}…", name.trim_end_matches(".exe")));
            let part = to.with_extension("download");
            if fs::copy(&from, &part).is_ok() {
                let _ = fs::rename(&part, &to);
            } else {
                let _ = fs::remove_file(&part);
            }
        }
    }

    fn fetch_ffmpeg(&self, status: &dyn Fn(String)) -> Result<(), String> {
        status("Finding ffmpeg…".into());
        let index = http::get_bytes(FFMPEG_INDEX, &[], 4 << 20).map_err(|e| format!("Couldn't reach PyPI: {e}"))?;
        let index: serde_json::Value = serde_json::from_slice(&index).map_err(|e| e.to_string())?;
        let wheel = index["urls"]
            .as_array()
            .and_then(|urls| urls.iter().find(|u| u["filename"].as_str().is_some_and(|f| f.ends_with("win_amd64.whl"))))
            .and_then(|u| u["url"].as_str())
            .ok_or("Couldn't find a Windows ffmpeg build")?
            .to_string();
        let tmp = self.dir.join("ffmpeg.whl.part");
        fetch(&wheel, &tmp, "ffmpeg", status)?;
        let result = (|| {
            let file = fs::File::open(&tmp).map_err(|e| e.to_string())?;
            let mut zip = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
            let name = zip
                .file_names()
                .find(|n| n.contains("binaries/ffmpeg") && n.ends_with(".exe"))
                .map(str::to_string)
                .ok_or("ffmpeg.exe not found in the package")?;
            let mut entry = zip.by_name(&name).map_err(|e| e.to_string())?;
            let out = self.dir.join("ffmpeg.exe.part");
            let mut f = fs::File::create(&out).map_err(|e| e.to_string())?;
            std::io::copy(&mut entry, &mut f).map_err(|e| e.to_string())?;
            drop(f);
            fs::rename(&out, self.ffmpeg()).map_err(|e| e.to_string())
        })();
        let _ = fs::remove_file(&tmp);
        result.map_err(|e| format!("Couldn't unpack ffmpeg: {e}"))
    }
}

/// A command for one of the tools, without a console window and with UTF-8 output.
pub fn command(exe: &Path) -> Command {
    let mut cmd = Command::new(exe);
    cmd.env("PYTHONIOENCODING", "utf-8").env("PYTHONUTF8", "1");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

fn is_old(path: &Path) -> bool {
    let modified = fs::metadata(path).and_then(|m| m.modified()).unwrap_or(SystemTime::UNIX_EPOCH);
    SystemTime::now().duration_since(modified).unwrap_or_default() > UPDATE_EVERY
}

fn touch(path: &Path) {
    if let Ok(f) = fs::OpenOptions::new().append(true).open(path) {
        let _ = f.set_modified(SystemTime::now());
    }
}

/// Downloads `url` to `dest` (through a .part file), reporting progress.
fn fetch(url: &str, dest: &Path, name: &str, status: &dyn Fn(String)) -> Result<(), String> {
    status(format!("Downloading {name}…"));
    let r = http::open(url, &[], 120).map_err(|e| format!("Couldn't download {name}: {e}"))?;
    if r.status() >= 400 {
        return Err(format!("Couldn't download {name}: HTTP {}", r.status()));
    }
    let total: u64 = r.header("Content-Length").and_then(|v| v.parse().ok()).unwrap_or(0);
    let part = dest.with_extension("download");
    let mut out = fs::File::create(&part).map_err(|e| e.to_string())?;
    let mut reader = r.into_reader();
    let mut buf = vec![0u8; 1 << 16];
    let (mut got, mut shown) = (0u64, 0u64);
    loop {
        let n = reader.read(&mut buf).map_err(|e| format!("Couldn't download {name}: {e}"))?;
        if n == 0 {
            break;
        }
        out.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        got += n as u64;
        if total > 0 && got * 100 / total != shown {
            shown = got * 100 / total;
            status(format!("Downloading {name}… {shown}%"));
        }
    }
    drop(out);
    if total > 0 && got < total {
        let _ = fs::remove_file(&part);
        return Err(format!("The {name} download was cut off. Try again."));
    }
    fs::rename(&part, dest).map_err(|e| e.to_string())
}
