//! Strategy: yt-dlp (YouTube, TikTok, Instagram, Facebook, X, Pinterest videos).

use super::{clean_title, ext_from_url, image, json_str, json_u32, VIDEO_EXTS};
use crate::http::{browser_headers, BROWSER_UA};
use crate::model::{Kind, Media, Mode, Post, Quality};
use crate::tools::{self, Tools};
use serde_json::Value;

const COMPAT_V: &str = "[vcodec~=?'^(avc|h264|hvc|hev|h265)']";
const COMPAT_A: &str = "[acodec~='^(mp4a|aac)']";

/// A format selector that prefers H.264/H.265 with AAC audio (plays everywhere,
/// including the Windows Photos app), capped at `max_height` when given.
pub fn compat_selector(max_height: Option<u32>) -> String {
    let cap = max_height.map(|h| format!("[height<=?{h}]")).unwrap_or_default();
    let mut parts: Vec<String> = Vec::new();
    if let Some(h) = max_height {
        let exact = format!("[height={h}]");
        parts.push(format!("bv{exact}{COMPAT_V}+ba")); // picked resolution, compatible
        parts.push(format!("b{exact}{COMPAT_V}"));
        parts.push(format!("bv{exact}+ba")); // picked resolution, any codec
    }
    parts.push(format!("bv{cap}{COMPAT_V}+ba{COMPAT_A}"));
    parts.push(format!("bv{cap}{COMPAT_V}+ba"));
    parts.push(format!("b{cap}{COMPAT_V}"));
    parts.push(format!("b{cap}"));
    parts.push(format!("bv*{cap}+ba"));
    parts.push("b".into());
    parts.join("/")
}

/// Base arguments for every yt-dlp run.
pub fn base_args(tools: &Tools) -> Vec<String> {
    let mut args: Vec<String> = vec![
        "--no-warnings".into(),
        "--socket-timeout".into(),
        "20".into(),
        "--add-header".into(),
        format!("User-Agent:{BROWSER_UA}"),
    ];
    if tools.has_ffmpeg() {
        args.push("--ffmpeg-location".into());
        args.push(tools.ffmpeg().to_string_lossy().into_owned());
    }
    args
}

fn is_compat_codec(vcodec: &str) -> bool {
    ["avc", "h264", "hvc", "hev", "h265"].iter().any(|p| vcodec.starts_with(p))
}

fn entry_to_media(entry: &Value, page_url: &str, index: Option<usize>, compat_heights_only: bool) -> Option<Media> {
    let formats: Vec<&Value> = entry["formats"].as_array().map(|a| a.iter().filter(|f| json_str(&f["url"]).is_some()).collect()).unwrap_or_default();
    let mut thumbs: Vec<&Value> =
        entry["thumbnails"].as_array().map(|a| a.iter().filter(|t| json_str(&t["url"]).is_some()).collect()).unwrap_or_default();
    thumbs.sort_by(|a, b| {
        let key = |t: &Value| {
            let area = t["width"].as_f64().unwrap_or(0.0) * t["height"].as_f64().unwrap_or(0.0);
            (area, t["preference"].as_f64().unwrap_or(0.0))
        };
        key(a).partial_cmp(&key(b)).unwrap_or(std::cmp::Ordering::Equal)
    });
    let best_thumb = thumbs.last().and_then(|t| json_str(&t["url"])).or_else(|| json_str(&entry["thumbnail"])).map(str::to_string);

    let video_formats: Vec<&Value> = formats
        .iter()
        .copied()
        .filter(|f| {
            json_str(&f["vcodec"]).unwrap_or("none") != "none" || json_str(&f["ext"]).is_some_and(|e| VIDEO_EXTS.contains(&e))
        })
        .collect();

    if video_formats.is_empty() {
        // yt-dlp found the post but no playable video: it's an image.
        let thumb = best_thumb?;
        let mut ext = ext_from_url(&thumb, "jpg");
        if !["jpg", "jpeg", "png", "webp", "heic", "gif"].contains(&ext.as_str()) {
            ext = "jpg".into();
        }
        let headers = thumbs
            .last()
            .and_then(|t| t["http_headers"].as_object())
            .map(|h| h.iter().filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string()))).collect::<Vec<_>>())
            .filter(|h| !h.is_empty())
            .unwrap_or_else(browser_headers);
        let mut m = Media::new(
            Kind::Image,
            vec![Quality { label: "Original".into(), mode: Mode::Direct { url: thumb.clone() }, headers: headers.clone(), ext }],
        );
        m.thumbnail = Some(thumb);
        m.thumb_headers = headers;
        m.width = json_u32(&entry["width"]);
        m.height = json_u32(&entry["height"]);
        return Some(m);
    }

    let mut listed = video_formats.clone();
    let mut narrowed = false;
    if compat_heights_only {
        // Only offer sizes that exist as H.264/H.265, so nothing needs re-encoding
        // (YouTube's 1440p/4K are VP9/AV1 only).
        let compat: Vec<&Value> =
            video_formats.iter().copied().filter(|f| is_compat_codec(json_str(&f["vcodec"]).unwrap_or(""))).collect();
        if !compat.is_empty() {
            listed = compat;
            narrowed = true;
        }
    }
    let mut heights: Vec<u32> = listed.iter().filter_map(|f| json_u32(&f["height"])).collect();
    heights.sort_unstable_by(|a, b| b.cmp(a));
    heights.dedup();
    // Label by the short side, so portrait 720x1280 reads "720p", not "1280p".
    let short_side = |h: u32| -> u32 {
        video_formats
            .iter()
            .find(|f| json_u32(&f["height"]) == Some(h))
            .map(|f| json_u32(&f["width"]).map_or(h, |w| w.min(h)))
            .unwrap_or(h)
    };
    let (mut width, mut height) = (json_u32(&entry["width"]), json_u32(&entry["height"]));
    if narrowed {
        if let Some(&top_h) = heights.first() {
            // Show the size of the best option actually offered.
            let top = listed
                .iter()
                .filter(|f| json_u32(&f["height"]) == Some(top_h))
                .max_by_key(|f| json_u32(&f["width"]).unwrap_or(0));
            if let Some(top) = top {
                width = json_u32(&top["width"]);
                height = json_u32(&top["height"]);
            }
        }
    }
    let mut qualities =
        vec![Quality { label: "Best".into(), mode: Mode::YtDlp { selector: compat_selector(None) }, headers: browser_headers(), ext: "mp4".into() }];
    for &h in heights.iter().take(5) {
        qualities.push(Quality {
            label: format!("{}p", short_side(h)),
            mode: Mode::YtDlp { selector: compat_selector(Some(h)) },
            headers: browser_headers(),
            ext: "mp4".into(),
        });
    }
    let mut m = Media::new(Kind::Video, qualities);
    m.thumbnail = best_thumb;
    m.thumb_headers = browser_headers();
    m.width = width;
    m.height = height.or_else(|| heights.first().copied());
    m.duration = entry["duration"].as_f64();
    m.page_url = Some(page_url.to_string());
    m.playlist_index = index;
    Some(m)
}

/// Runs `yt-dlp -J` and returns the post's info, or the error text.
pub fn info(tools: &Tools, url: &str, no_playlist: bool) -> Result<Option<Value>, String> {
    let mut cmd = tools::command(&tools.ytdlp());
    cmd.args(base_args(tools)).args(["-J", "--ignore-no-formats-error"]);
    if no_playlist {
        cmd.arg("--no-playlist");
    }
    let out = cmd.arg("--").arg(url).output().map_err(|e| format!("yt-dlp couldn't start: {e}"))?;
    let stdout = String::from_utf8_lossy(&out.stdout);
    if !out.status.success() && stdout.trim().is_empty() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(err.lines().filter(|l| !l.trim().is_empty()).last().unwrap_or("yt-dlp failed").to_string());
    }
    let value: Value = serde_json::from_str(stdout.trim()).map_err(|e| format!("yt-dlp output: {e}"))?;
    Ok((!value.is_null()).then_some(value))
}

pub fn strategy(tools: &Tools, url: &str, platform: &str) -> Result<Option<Post>, String> {
    let is_youtube = platform == "youtube";
    // A watch?v=…&list=… link means "this video", not the whole playlist.
    let Some(info) = info(tools, url, is_youtube)? else { return Ok(None) };
    let page_url = json_str(&info["webpage_url"]).unwrap_or(url).to_string();

    let mut media: Vec<Media> = Vec::new();
    let entries = info["entries"].as_array().filter(|e| !e.is_empty());
    match entries {
        Some(entries) => {
            for (i, entry) in entries.iter().enumerate() {
                if entry.is_object() {
                    media.extend(entry_to_media(entry, &page_url, Some(i + 1), is_youtube));
                }
            }
        }
        None => media.extend(entry_to_media(&info, &page_url, None, is_youtube)),
    }
    // Some extractors (e.g. TikTok photo posts) list slides as extra images.
    for img in info["images"].as_array().into_iter().flatten() {
        if let Some(u) = json_str(&img["url"]) {
            media.push(image(u, json_u32(&img["width"]), json_u32(&img["height"]), None, None));
        }
    }
    // TikTok videos have a full-size cover photo; offer it as an image too.
    if platform == "tiktok" && entries.is_none() && !media.is_empty() && media.iter().all(|m| m.kind == Kind::Video) {
        let thumbs = info["thumbnails"].as_array().cloned().unwrap_or_default();
        let cover = |id: &str| thumbs.iter().find(|t| t["id"].as_str() == Some(id)).and_then(|t| json_str(&t["url"])).map(str::to_string);
        if let Some(cover) = cover("cover").or_else(|| cover("originCover")) {
            media.push(image(&cover, None, None, Some("jpg"), None));
        }
    }
    if media.is_empty() {
        return Ok(None);
    }
    let title = json_str(&info["title"]).or_else(|| json_str(&info["description"]));
    let author = json_str(&info["uploader"]).or_else(|| json_str(&info["channel"])).or_else(|| json_str(&info["uploader_id"]));
    let id = match &info["id"] {
        Value::String(s) if !s.is_empty() => s.clone(),
        Value::Number(n) => n.to_string(),
        _ => "media".into(),
    };
    Ok(Some(Post { platform: platform.into(), title: clean_title(title), author: author.map(str::to_string), media, id }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn selector_prefers_compatible_codecs() {
        let s = compat_selector(Some(720));
        assert!(s.starts_with("bv[height=720][vcodec~=?'^(avc|h264|hvc|hev|h265)']+ba/"));
        assert!(s.ends_with("/b"));
        assert!(!compat_selector(None).contains("height="));
    }

    #[test]
    fn video_entry_gets_qualities_labelled_by_short_side() {
        let entry = json!({
            "formats": [
                {"url": "u1", "vcodec": "avc1", "height": 1280, "width": 720},
                {"url": "u2", "vcodec": "avc1", "height": 640, "width": 360},
                {"url": "u3", "vcodec": "none", "acodec": "mp4a"}
            ],
            "thumbnails": [{"url": "t-small", "width": 10, "height": 10}, {"url": "t-big", "width": 100, "height": 100}],
            "duration": 12.5
        });
        let m = entry_to_media(&entry, "https://page", None, false).unwrap();
        assert_eq!(m.kind, Kind::Video);
        let labels: Vec<&str> = m.qualities.iter().map(|q| q.label.as_str()).collect();
        assert_eq!(labels, ["Best", "720p", "360p"]);
        assert_eq!(m.thumbnail.as_deref(), Some("t-big"));
        assert_eq!(m.duration, Some(12.5));
    }

    #[test]
    fn entry_without_video_is_an_image() {
        let entry = json!({"formats": [], "thumbnails": [{"url": "https://a.com/x.webp", "width": 5, "height": 5}]});
        let m = entry_to_media(&entry, "p", None, false).unwrap();
        assert_eq!(m.kind, Kind::Image);
        assert_eq!(m.qualities[0].ext, "webp");
    }
}
