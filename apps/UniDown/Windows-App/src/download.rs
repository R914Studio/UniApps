//! Saves media to the download folder, reporting progress as it goes.

use crate::extract::ytdlp;
use crate::http;
use crate::model::{Media, Mode, Post, Quality};
use crate::tools::{self, Tools};
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{SystemTime, UNIX_EPOCH};

pub enum Progress {
    /// 0.0 ..= 1.0
    Fraction(f32),
    /// Size unknown: bytes so far.
    Bytes(u64),
}

/// "UNIDOWN_tiktok_7312…_2.mp4", like the web version.
pub fn file_name(post: &Post, index: usize, ext: &str) -> String {
    let safe_id: String = post.id.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-').take(40).collect();
    let safe_id = if safe_id.is_empty() { "media".into() } else { safe_id };
    let suffix = if post.media.len() > 1 { format!("_{}", index + 1) } else { String::new() };
    format!("UNIDOWN_{}_{safe_id}{suffix}.{ext}", post.platform)
}

/// `name` in `folder`, or "name (2).ext", "name (3).ext"… if it's taken.
fn free_path(folder: &Path, name: &str) -> PathBuf {
    let path = folder.join(name);
    if !path.exists() {
        return path;
    }
    let (stem, ext) = name.rsplit_once('.').unwrap_or((name, ""));
    (2..)
        .map(|n| folder.join(if ext.is_empty() { format!("{stem} ({n})") } else { format!("{stem} ({n}).{ext}") }))
        .find(|p| !p.exists())
        .unwrap()
}

/// Downloads one item at the chosen quality into `folder`; returns the saved file.
pub fn save(
    tools: &Tools,
    post: &Post,
    index: usize,
    quality: usize,
    folder: &Path,
    progress: &mut dyn FnMut(Progress),
) -> Result<PathBuf, String> {
    let media = &post.media[index];
    let q = &media.qualities[quality.min(media.qualities.len() - 1)];
    fs::create_dir_all(folder).map_err(|e| format!("Couldn't create the folder {}: {e}", folder.display()))?;
    match &q.mode {
        Mode::Direct { url } => {
            let dest = free_path(folder, &file_name(post, index, &q.ext));
            fetch(url, q, &dest, progress)?;
            Ok(dest)
        }
        Mode::YtDlp { selector } => {
            let file = run_ytdlp(tools, media, q, selector, post.platform == "web", progress)?;
            let ext = file.extension().and_then(|e| e.to_str()).unwrap_or("mp4").to_string();
            let dest = free_path(folder, &file_name(post, index, &ext));
            if fs::rename(&file, &dest).is_err() {
                fs::copy(&file, &dest).map_err(|e| format!("Couldn't save the file: {e}"))?;
            }
            if let Some(dir) = file.parent() {
                let _ = fs::remove_dir_all(dir);
            }
            Ok(dest)
        }
    }
}

fn fetch(url: &str, q: &Quality, dest: &Path, progress: &mut dyn FnMut(Progress)) -> Result<(), String> {
    let refused = "The platform refused to serve this file. Try checking the link again.";
    let r = http::open(url, &q.headers, 120).map_err(|_| refused.to_string())?;
    if r.status() >= 400 {
        return Err(refused.into());
    }
    let total: u64 = r.header("Content-Length").and_then(|v| v.parse().ok()).unwrap_or(0);
    let part = dest.with_extension("part");
    let result = (|| {
        let mut out = fs::File::create(&part).map_err(|e| format!("Couldn't write the file: {e}"))?;
        let mut reader = r.into_reader();
        let mut buf = vec![0u8; 1 << 16];
        let mut got = 0u64;
        loop {
            let n = reader.read(&mut buf).map_err(|e| format!("The download stopped: {e}"))?;
            if n == 0 {
                break;
            }
            out.write_all(&buf[..n]).map_err(|e| format!("Couldn't write the file: {e}"))?;
            got += n as u64;
            progress(if total > 0 { Progress::Fraction(got as f32 / total as f32) } else { Progress::Bytes(got) });
        }
        if got == 0 {
            return Err("The platform sent an empty file. Try checking the link again.".to_string());
        }
        drop(out);
        fs::rename(&part, dest).map_err(|e| format!("Couldn't save the file: {e}"))
    })();
    if result.is_err() {
        let _ = fs::remove_file(&part);
    }
    result
}

fn run_ytdlp(
    tools: &Tools,
    media: &Media,
    q: &Quality,
    selector: &str,
    web: bool,
    progress: &mut dyn FnMut(Progress),
) -> Result<PathBuf, String> {
    let page = media.page_url.as_deref().ok_or("This item can't be downloaded. Try checking the link again.")?;
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos();
    let work = std::env::temp_dir().join(format!("unidown_{stamp}"));
    fs::create_dir_all(&work).map_err(|e| e.to_string())?;

    let mut cmd = tools::command(&tools.ytdlp());
    cmd.args(ytdlp::base_args(tools));
    let format = if tools.has_ffmpeg() { selector } else { "b" }; // without ffmpeg: single files only
    cmd.args(["-f", format, "-S", "res,vcodec:h264,acodec:aac,ext:mp4:m4a", "--merge-output-format", "mp4"]);
    cmd.args(["--retries", "3", "--newline", "--no-part", "--progress-template"]);
    cmd.arg("download:UD %(progress.downloaded_bytes)s %(progress.total_bytes)s %(progress.total_bytes_estimate)s");
    cmd.arg("-o").arg(work.join("%(id)s.%(ext)s"));
    match media.playlist_index {
        Some(i) => {
            cmd.args(["--playlist-items", &i.to_string()]);
        }
        None => {
            cmd.arg("--no-playlist");
        }
    }
    if web {
        for (k, v) in &q.headers {
            cmd.arg("--add-header").arg(format!("{k}:{v}"));
        }
    }
    cmd.arg("--").arg(page).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = cmd.spawn().map_err(|e| format!("yt-dlp couldn't start: {e}"))?;
    let stderr = child.stderr.take();
    let err_thread = std::thread::spawn(move || {
        let mut s = String::new();
        if let Some(mut e) = stderr {
            let _ = e.read_to_string(&mut s);
        }
        s
    });
    if let Some(out) = child.stdout.take() {
        for line in BufReader::new(out).lines().map_while(Result::ok) {
            let Some(rest) = line.strip_prefix("UD ") else { continue };
            let nums: Vec<Option<f64>> = rest.split_whitespace().map(|n| n.parse().ok()).collect();
            let got = nums.first().copied().flatten().unwrap_or(0.0);
            let total = nums.get(1).copied().flatten().or(nums.get(2).copied().flatten()).unwrap_or(0.0);
            progress(if total > 0.0 { Progress::Fraction((got / total) as f32) } else { Progress::Bytes(got as u64) });
        }
    }
    let status = child.wait().map_err(|e| e.to_string())?;
    let err = err_thread.join().unwrap_or_default();
    let file = fs::read_dir(&work)
        .ok()
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.is_file() && !p.to_string_lossy().ends_with(".part") && !p.to_string_lossy().ends_with(".ytdl"))
        .max_by_key(|p| p.metadata().map(|m| m.len()).unwrap_or(0));
    match file {
        Some(f) if status.success() => Ok(f),
        _ => {
            let _ = fs::remove_dir_all(&work);
            let reason = err.lines().filter(|l| l.contains("ERROR")).last().unwrap_or("").trim().to_string();
            Err(if reason.is_empty() {
                "Download failed. The platform may be rate-limiting; try again shortly.".into()
            } else {
                format!("Download failed. {}", reason.trim_start_matches("ERROR:").trim())
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Kind, Media};

    #[test]
    fn names_match_the_web_version() {
        let mut post = Post { platform: "x".into(), title: "t".into(), author: None, media: vec![Media::new(Kind::Image, vec![])], id: "12/34".into() };
        assert_eq!(file_name(&post, 0, "jpg"), "UNIDOWN_x_1234.jpg");
        post.media.push(Media::new(Kind::Image, vec![]));
        assert_eq!(file_name(&post, 1, "jpg"), "UNIDOWN_x_1234_2.jpg");
    }
}
