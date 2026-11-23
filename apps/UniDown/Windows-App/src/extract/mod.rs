//! Turns a pasted link into a `Post`. A port of the web version's
//! app/extractors.py: each platform has an ordered list of strategies, tried in
//! turn; no logins or cookies, only publicly reachable data.

mod facebook;
mod fxtwitter;
mod gallerydl;
mod opengraph;
mod snapchat;
pub mod web;
pub mod ytdlp;

use crate::http::{self, browser_headers};
use crate::model::{Kind, Media, Mode, Post, Quality};
use crate::tools::Tools;
use regex::Regex;
use std::sync::LazyLock;
use url::Url;

pub const VIDEO_EXTS: &[&str] = &["mp4", "webm", "mov", "m4v", "mkv"];
pub const IMAGE_EXTS: &[&str] = &["jpg", "jpeg", "png", "webp", "heic", "gif", "avif"];

/// A strategy: `Ok(None)` means "nothing here", `Err` carries the reason.
type Strategy = fn(&Tools, &str, &str) -> Result<Option<Post>, String>;

const PLATFORMS: &[(&str, &[&str])] = &[
    ("tiktok", &["tiktok.com"]),
    ("instagram", &["instagram.com", "instagr.am"]),
    ("facebook", &["facebook.com", "fb.watch", "fb.com", "fb.me"]),
    ("x", &["x.com", "twitter.com", "t.co", "fxtwitter.com", "vxtwitter.com", "fixupx.com"]),
    ("snapchat", &["snapchat.com"]),
    ("youtube", &["youtube.com", "youtu.be", "youtube-nocookie.com"]),
    ("pinterest", &["pin.it"]),
];

static PINTEREST_HOST: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(^|\.)pinterest\.(com|[a-z]{2}|co\.[a-z]{2}|com\.[a-z]{2})$").unwrap());

pub fn platform_name(platform: &str) -> &str {
    match platform {
        "tiktok" => "TikTok",
        "instagram" => "Instagram",
        "facebook" => "Facebook",
        "x" => "X",
        "snapchat" => "Snapchat",
        "youtube" => "YouTube",
        "pinterest" => "Pinterest",
        "web" => "Website",
        other => other,
    }
}

pub fn host(url: &str) -> String {
    Url::parse(url).ok().and_then(|u| u.host_str().map(str::to_lowercase)).unwrap_or_default()
}

pub fn detect_platform(url: &str) -> Option<&'static str> {
    let host = host(url);
    if host.is_empty() {
        return None;
    }
    for (name, domains) in PLATFORMS {
        if domains.iter().any(|d| host == *d || host.ends_with(&format!(".{d}"))) {
            return Some(name);
        }
    }
    PINTEREST_HOST.is_match(&host).then_some("pinterest")
}

/// Pulls the first URL out of pasted text ("Check this out https://…").
pub fn normalize_url(raw: &str) -> String {
    static FIRST_URL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"https?://\S+").unwrap());
    let raw = raw.trim();
    let url = match FIRST_URL.find(raw) {
        Some(m) => m.as_str().to_string(),
        None if raw.starts_with("http://") || raw.starts_with("https://") => raw.to_string(),
        None => format!("https://{raw}"),
    };
    url.trim_end_matches([')', '.', ',', ';', '\'', '"']).to_string()
}

/// A usable http(s) link, or `None`.
pub fn valid_link(raw: &str) -> Option<String> {
    let url = normalize_url(raw);
    let parsed = Url::parse(&url).ok()?;
    (matches!(parsed.scheme(), "http" | "https") && parsed.host_str().is_some_and(|h| !h.is_empty())).then_some(url)
}

pub fn ext_from_url(url: &str, default: &str) -> String {
    static EXT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\.([a-zA-Z0-9]{2,5})$").unwrap());
    let path = Url::parse(url).map(|u| u.path().to_string()).unwrap_or_default();
    EXT.captures(&path).map(|c| c[1].to_lowercase()).unwrap_or_else(|| default.to_string())
}

/// An image with one "Original" quality.
pub fn image(url: &str, w: Option<u32>, h: Option<u32>, ext: Option<&str>, thumb: Option<&str>) -> Media {
    let mut ext = ext.map(str::to_lowercase).unwrap_or_else(|| ext_from_url(url, "jpg"));
    if !IMAGE_EXTS.contains(&ext.as_str()) {
        ext = "jpg".into();
    }
    let mut m = Media::new(
        Kind::Image,
        vec![Quality { label: "Original".into(), mode: Mode::Direct { url: url.into() }, headers: browser_headers(), ext }],
    );
    m.thumbnail = Some(thumb.unwrap_or(url).to_string());
    m.thumb_headers = browser_headers();
    m.width = w;
    m.height = h;
    m
}

/// A video file with one quality, fetched directly.
pub fn direct_video(url: &str, label: &str, thumb: Option<String>) -> Media {
    let mut m = Media::new(
        Kind::Video,
        vec![Quality { label: label.into(), mode: Mode::Direct { url: url.into() }, headers: browser_headers(), ext: "mp4".into() }],
    );
    m.thumbnail = thumb;
    m.thumb_headers = browser_headers();
    m
}

pub fn clean_title(text: Option<&str>) -> String {
    let Some(text) = text.filter(|t| !t.trim().is_empty()) else { return "Untitled post".into() };
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut chars = text.chars();
    let short: String = chars.by_ref().take(140).collect();
    if chars.next().is_some() {
        format!("{short}…")
    } else {
        short
    }
}

/// The content of a `<meta property|name="…">` tag.
pub fn og(page: &str, prop: &str) -> Option<String> {
    let p = regex::escape(prop);
    for pat in [
        format!(r#"(?i)<meta[^>]+(?:property|name)=["']{p}["'][^>]+content=["']([^"']+)["']"#),
        format!(r#"(?i)<meta[^>]+content=["']([^"']+)["'][^>]+(?:property|name)=["']{p}["']"#),
    ] {
        if let Some(c) = Regex::new(&pat).ok()?.captures(page) {
            return Some(html_escape::decode_html_entities(&c[1]).into_owned());
        }
    }
    None
}

pub fn json_u32(v: &serde_json::Value) -> Option<u32> {
    v.as_f64().filter(|n| *n > 0.0).map(|n| n as u32)
}

pub fn json_str(v: &serde_json::Value) -> Option<&str> {
    v.as_str().filter(|s| !s.is_empty())
}

fn strategies(platform: &str) -> Vec<(&'static str, Strategy)> {
    let yt: (&str, Strategy) = ("yt-dlp", ytdlp::strategy);
    let gdl: (&str, Strategy) = ("gallery-dl", gallerydl::strategy);
    let og: (&str, Strategy) = ("opengraph", opengraph::strategy);
    match platform {
        "x" => vec![("fxtwitter", fxtwitter::strategy), yt, gdl],
        "tiktok" | "instagram" => vec![yt, gdl, og],
        "facebook" => vec![yt, gdl, ("facebook post", facebook::strategy), og],
        "snapchat" => vec![("snapchat", snapchat::strategy), yt, og],
        "youtube" => vec![yt],
        // gallery-dl returns image pins at full size and skips video pins (HLS),
        // which yt-dlp then handles.
        "pinterest" => vec![gdl, yt, og],
        _ => vec![],
    }
}

/// Old story.php / permalink.php links now fail; rewrite them to /{id}/posts/{post}.
fn canonical_facebook(url: &str) -> String {
    let Ok(parsed) = Url::parse(url) else { return url.into() };
    if !matches!(parsed.path().trim_end_matches('/'), "/story.php" | "/permalink.php") {
        return url.into();
    }
    let q = |key: &str| parsed.query_pairs().find(|(k, _)| k == key).map(|(_, v)| v.into_owned()).unwrap_or_default();
    let (post, owner) = (q("story_fbid"), q("id"));
    static SAFE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[\w.-]+$").unwrap());
    if !(SAFE.is_match(&post) && SAFE.is_match(&owner)) {
        return url.into();
    }
    format!("https://www.facebook.com/{owner}/posts/{post}")
}

/// Expands share links like vt.tiktok.com/XXXX so every strategy sees the real post.
fn resolve_short_link(url: &str, platform: &str) -> String {
    if platform == "facebook" {
        return canonical_facebook(url);
    }
    let Ok(parsed) = Url::parse(url) else { return url.into() };
    let host = parsed.host_str().unwrap_or("").to_lowercase();
    let short = (platform == "tiktok" && (host == "vt.tiktok.com" || host == "vm.tiktok.com" || parsed.path().starts_with("/t/")))
        || (platform == "pinterest" && host == "pin.it");
    if !short {
        return url.into();
    }
    let Ok(r) = http::open(url, &browser_headers(), 20) else { return url.into() };
    let mut final_url = r.get_url().to_string();
    if detect_platform(&final_url) != Some(platform) {
        return url.into();
    }
    if let Some(i) = final_url.find(['?', '#']) {
        final_url.truncate(i); // drop tracking parameters
    }
    if platform == "pinterest" {
        static SENT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"/sent/?$").unwrap());
        final_url = SENT.replace(&final_url, "/").into_owned(); // pin.it -> /pin/<id>/sent/
    }
    final_url
}

/// Checks a link: social platforms use their strategies, anything else is
/// scanned as an ordinary web page.
pub fn extract(raw: &str, tools: &Tools) -> Result<Post, String> {
    let url = normalize_url(raw);
    let Some(platform) = detect_platform(&url) else { return web::extract_web(&url) };
    let url = resolve_short_link(&url, platform);

    let list = strategies(platform);
    let mut errors: Vec<String> = Vec::new();
    let mut best: Option<Post> = None;
    for (i, (name, strategy)) in list.iter().enumerate() {
        let mut res = match strategy(tools, &url, platform) {
            Ok(Some(res)) if !res.media.is_empty() => res,
            Ok(_) => continue,
            Err(e) => {
                errors.push(format!("{name}: {e}"));
                continue;
            }
        };
        let better = best.as_ref().is_none_or(|b| res.media.len() > b.media.len());
        if better {
            if let Some(b) = &best {
                if res.title == "Untitled post" {
                    res.title = b.title.clone();
                    res.author = res.author.or_else(|| b.author.clone());
                }
            }
            best = Some(res);
        }
        // A result with a video is final. An image-only result may be just the
        // cover of a slideshow, so later strategies get a chance to find more.
        let has_video = best.as_ref().is_some_and(|b| b.media.iter().any(|m| m.kind == Kind::Video));
        if has_video || i == list.len() - 1 || *name != "yt-dlp" {
            break;
        }
    }
    if let Some(best) = best {
        return Ok(best);
    }

    let low: Vec<String> = errors.iter().map(|e| e.to_lowercase()).collect();
    let any = |f: &dyn Fn(&str) -> bool| low.iter().any(|e| f(e));
    if platform == "tiktok" && any(&|e| e.contains("comfortable for some audiences") || (e.contains("age") && e.contains("log in"))) {
        return Err("TikTok marks this video as sensitive (age-restricted), so it can only be viewed by a logged-in \
                    account. UniDown doesn't log in, so it can't download this one."
            .into());
    }
    if any(&|e| e.contains("login") || e.contains("log in") || e.contains("empty media response")) {
        return Err("This post can't be fetched without logging in (common for Instagram photo posts). \
                    Videos and Reels usually work."
            .into());
    }
    if platform == "snapchat" {
        return Err("Snapchat isn't showing this snap on the web. It may be restricted, under review or only viewable \
                    in the Snapchat app. Try again later, or try another snap."
            .into());
    }
    if any(&|e| e.contains("not recognized") || e.contains("cannot find the file") || e.contains("program not found")) {
        return Err("UniDown's download tools are missing. Restart UniDown to set them up again.".into());
    }
    Err("Couldn't find downloadable media at that link. Make sure the post is public and the URL is correct.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_platforms() {
        assert_eq!(detect_platform("https://www.tiktok.com/@a/video/1"), Some("tiktok"));
        assert_eq!(detect_platform("https://vt.tiktok.com/ZS123/"), Some("tiktok"));
        assert_eq!(detect_platform("https://x.com/a/status/1"), Some("x"));
        assert_eq!(detect_platform("https://pin.it/abc"), Some("pinterest"));
        assert_eq!(detect_platform("https://www.pinterest.co.uk/pin/1/"), Some("pinterest"));
        assert_eq!(detect_platform("https://youtu.be/abc"), Some("youtube"));
        assert_eq!(detect_platform("https://example.com/page"), None);
        assert_eq!(detect_platform("https://notx.com/"), None);
    }

    #[test]
    fn normalizes_pasted_text() {
        assert_eq!(normalize_url("look at this https://x.com/a/status/1)."), "https://x.com/a/status/1");
        assert_eq!(normalize_url("  youtube.com/watch?v=abc "), "https://youtube.com/watch?v=abc");
        assert!(valid_link("not a link at all").is_none());
        assert!(valid_link("https://example.com/a.jpg").is_some());
    }

    #[test]
    fn rewrites_old_facebook_links() {
        assert_eq!(
            canonical_facebook("https://m.facebook.com/story.php?story_fbid=123&id=456"),
            "https://www.facebook.com/456/posts/123"
        );
        assert_eq!(canonical_facebook("https://www.facebook.com/watch/?v=1"), "https://www.facebook.com/watch/?v=1");
    }

    #[test]
    fn titles_are_cleaned() {
        assert_eq!(clean_title(None), "Untitled post");
        assert_eq!(clean_title(Some("  a\n\n b ")), "a b");
        assert!(clean_title(Some(&"x".repeat(200))).ends_with('…'));
    }

    #[test]
    fn reads_meta_tags() {
        let page = r#"<meta property="og:image" content="https://a.com/i.jpg?a=1&amp;b=2"><meta content="T" name="og:title">"#;
        assert_eq!(og(page, "og:image").as_deref(), Some("https://a.com/i.jpg?a=1&b=2"));
        assert_eq!(og(page, "og:title").as_deref(), Some("T"));
    }
}

/// Live checks against real sites. Run with: cargo test -- --ignored --nocapture
#[cfg(test)]
mod live {
    use super::*;
    use crate::download;

    #[test]
    #[ignore]
    fn youtube_video_is_found_and_saved() {
        let tools = Tools::new();
        tools.prepare(&|m| println!("{m}")).unwrap();
        let post = extract("https://www.youtube.com/watch?v=jNQXAC9IVRw", &tools).unwrap();
        println!("{} by {:?}: {} item(s)", post.title, post.author, post.media.len());
        let m = &post.media[0];
        assert_eq!(m.kind, Kind::Video);
        println!("qualities: {:?}", m.qualities.iter().map(|q| &q.label).collect::<Vec<_>>());
        let dir = std::env::temp_dir().join("unidown_live_test");
        let path = download::save(&tools, &post, 0, m.qualities.len() - 1, &dir, &mut |_| {}).unwrap();
        let size = std::fs::metadata(&path).unwrap().len();
        println!("saved {} ({size} bytes)", path.display());
        assert!(size > 10_000);
    }

    #[test]
    #[ignore]
    fn web_page_images_are_found_and_saved() {
        let tools = Tools::new();
        let post = extract("https://www.rust-lang.org/", &tools).unwrap();
        println!("{}: {} item(s)", post.title, post.media.len());
        let i = post.media.iter().position(|m| m.kind == Kind::Image).unwrap();
        let dir = std::env::temp_dir().join("unidown_live_test");
        let path = crate::download::save(&tools, &post, i, 0, &dir, &mut |_| {}).unwrap();
        println!("saved {}", path.display());
        assert!(std::fs::metadata(&path).unwrap().len() > 0);
    }
}
