//! Strategy: gallery-dl (image posts, carousels, TikTok slides, Pinterest).

use super::{clean_title, ext_from_url, image, json_str, json_u32, IMAGE_EXTS, VIDEO_EXTS};
use crate::http::{browser_headers, BROWSER_UA};
use crate::model::{Kind, Media, Mode, Post, Quality};
use crate::tools::{self, Tools};
use serde_json::Value;

// gallery-dl's message types in `--dump-json` output.
const DIRECTORY: u64 = 2;
const URL: u64 = 3;
const QUEUE: u64 = 6;

/// Runs `gallery-dl --dump-json` and returns its list of messages.
fn messages(tools: &Tools, url: &str) -> Result<Vec<Value>, String> {
    let out = tools::command(&tools.gallerydl())
        .args(["--dump-json", "-o"])
        .arg(format!("user-agent={BROWSER_UA}"))
        .args(["-o", "timeout=20", "-o", "videos=true", "-o", "image-range=1-60", "--"])
        .arg(url)
        .output()
        .map_err(|e| format!("gallery-dl couldn't start: {e}"))?;
    let stdout = String::from_utf8_lossy(&out.stdout);
    match serde_json::from_str::<Value>(stdout.trim()) {
        Ok(Value::Array(list)) => Ok(list),
        _ => {
            let err = String::from_utf8_lossy(&out.stderr);
            Err(err.lines().filter(|l| !l.trim().is_empty()).last().unwrap_or("gallery-dl found nothing").to_string())
        }
    }
}

fn find(kw: &Value, keys: &[&str]) -> Option<String> {
    keys.iter().find_map(|k| match &kw[*k] {
        Value::String(s) if !s.is_empty() => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    })
}

pub fn strategy(tools: &Tools, url: &str, platform: &str) -> Result<Option<Post>, String> {
    collect(tools, url, platform, 0)
}

fn collect(tools: &Tools, url: &str, platform: &str, depth: u32) -> Result<Option<Post>, String> {
    let msgs = messages(tools, url)?;
    let mut media: Vec<Media> = Vec::new();
    let (mut title, mut author, mut post_id, mut album_title) = (None, None, None, None);
    let mut queued: Vec<String> = Vec::new();
    for msg in &msgs {
        let Some(kind) = msg[0].as_u64() else { continue };
        if kind == DIRECTORY {
            album_title = album_title.or_else(|| find(&msg[1], &["title"]));
        }
        if kind == QUEUE {
            if let Some(u) = json_str(&msg[1]) {
                queued.push(u.to_string()); // e.g. a short link pointing at the real post
            }
        }
        if kind != URL {
            continue;
        }
        let Some(file_url) = json_str(&msg[1]).filter(|u| u.starts_with("http")) else { continue };
        let kw = &msg[2];
        let ext = json_str(&kw["extension"]).map(str::to_lowercase).unwrap_or_else(|| ext_from_url(file_url, "jpg"));
        title = title.or_else(|| find(kw, &["description", "caption", "content", "title"]));
        if author.is_none() {
            author = find(kw, &["username"]).or_else(|| {
                let a = ["author", "user", "pinner"].iter().map(|k| &kw[*k]).find(|v| v.is_object())?;
                find(a, &["name", "full_name", "nickname", "nick", "uniqueId", "username"])
            });
        }
        post_id = post_id.or_else(|| find(kw, &["post_id", "id", "tweet_id"]));
        if VIDEO_EXTS.contains(&ext.as_str()) {
            let mut m = Media::new(
                Kind::Video,
                vec![Quality { label: "Original".into(), mode: Mode::Direct { url: file_url.into() }, headers: browser_headers(), ext }],
            );
            m.thumbnail = find(kw, &["display_url", "thumbnail"]);
            m.thumb_headers = browser_headers();
            m.width = json_u32(&kw["width"]);
            m.height = json_u32(&kw["height"]);
            media.push(m);
        } else if IMAGE_EXTS.contains(&ext.as_str()) {
            media.push(image(file_url, json_u32(&kw["width"]), json_u32(&kw["height"]), Some(&ext), None));
        }
        // Anything else (e.g. the MP3 of a TikTok photo post) is skipped.
    }
    if media.is_empty() && depth == 0 {
        if let Some(next) = queued.first() {
            return collect(tools, next, platform, 1);
        }
    }
    if media.is_empty() {
        return Ok(None);
    }
    Ok(Some(Post {
        platform: platform.into(),
        title: clean_title(title.or(album_title).as_deref()),
        author,
        media,
        id: post_id.unwrap_or_else(|| "media".into()),
    }))
}
