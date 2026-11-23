//! Finds the images and videos on an ordinary web page (a port of the web
//! version's app/web_media.py).

use crate::http::{self, BROWSER_UA};
use crate::model::{Kind, Media, Mode, Post, Quality};
use regex::Regex;
use scraper::{ElementRef, Html};
use std::collections::HashSet;
use std::sync::LazyLock;
use url::Url;

const IMAGES: &[&str] = &["jpg", "jpeg", "png", "gif", "webp", "avif", "heic", "bmp", "svg", "tif", "tiff"];
const VIDEOS: &[&str] = &["mp4", "webm", "mov", "m4v", "mkv", "ogv", "avi"];
const STREAMS: &[&str] = &["m3u8", "mpd"];
const MAX_ITEMS: usize = 200;
const MAX_HTML: u64 = 5 * 1024 * 1024;

/// The part after the last dot of the URL's path, lowercased.
fn extension(url: &str) -> String {
    let path = Url::parse(url).map(|u| u.path().to_string()).unwrap_or_else(|_| url.to_string());
    path.rsplit('.').next().unwrap_or("").to_lowercase()
}

struct Candidate {
    url: String,
    kind: Kind,
    poster: Option<String>,
    width: Option<u32>,
    height: Option<u32>,
}

struct Scan {
    base: Url,
    found: Vec<Candidate>,
}

impl Scan {
    fn join(&self, raw: &str) -> Option<String> {
        let mut url = self.base.join(raw.trim()).ok()?;
        url.set_fragment(None);
        matches!(url.scheme(), "http" | "https").then(|| url.to_string())
    }

    fn add(&mut self, raw: Option<&str>, kind: Kind, poster: Option<&str>, width: Option<u32>, height: Option<u32>) {
        let Some(raw) = raw.filter(|r| !r.trim().is_empty()) else { return };
        if self.found.len() >= MAX_ITEMS * 5 {
            return;
        }
        if let Some(url) = self.join(raw) {
            let poster = poster.and_then(|p| self.join(p));
            self.found.push(Candidate { url, kind, poster, width, height });
        }
    }

    fn element(&mut self, el: ElementRef) {
        let tag = el.value().name();
        let a = |k: &str| el.value().attr(k);
        let in_video = el.ancestors().filter_map(ElementRef::wrap).any(|p| p.value().name() == "video");
        if tag == "video" {
            self.add(a("src"), Kind::Video, a("poster"), None, None);
        }
        if tag == "source" && in_video {
            let poster = el.ancestors().filter_map(ElementRef::wrap).find(|p| p.value().name() == "video").and_then(|v| v.value().attr("poster"));
            self.add(a("src"), Kind::Video, poster, None, None);
        }
        if (tag == "img" || tag == "source") && !in_video {
            let dim = |k: &str| a(k).filter(|v| !v.is_empty() && v.chars().all(|c| c.is_ascii_digit())).and_then(|v| v.parse().ok());
            for key in ["src", "data-src", "data-original", "data-lazy-src"] {
                self.add(a(key), Kind::Image, None, dim("width"), dim("height"));
            }
            for key in ["srcset", "data-srcset"] {
                // Keep the largest responsive alternative rather than every size.
                let best = a(key)
                    .unwrap_or("")
                    .split(',')
                    .filter_map(|entry| {
                        let parts: Vec<&str> = entry.split_whitespace().collect();
                        let url = *parts.first()?;
                        let score = parts
                            .get(1)
                            .and_then(|s| {
                                let digits: String = s.chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
                                digits.parse::<f64>().ok()
                            })
                            .unwrap_or(0.0);
                        Some((score, url))
                    })
                    .max_by(|x, y| x.0.total_cmp(&y.0));
                if let Some((_, url)) = best {
                    self.add(Some(url), Kind::Image, None, None, None);
                }
            }
        }
        if tag == "meta" {
            let key = a("property").or_else(|| a("name")).unwrap_or("").to_lowercase();
            if ["og:image", "og:image:url", "og:image:secure_url", "twitter:image", "twitter:image:src"].contains(&key.as_str()) {
                self.add(a("content"), Kind::Image, None, None, None);
            }
            if ["og:video", "og:video:url", "og:video:secure_url", "twitter:player:stream"].contains(&key.as_str()) {
                let raw = a("content").unwrap_or("");
                // og:video can also point at a player page.
                let ext = extension(raw);
                if VIDEOS.contains(&ext.as_str()) || STREAMS.contains(&ext.as_str()) {
                    self.add(Some(raw), Kind::Video, None, None, None);
                }
            }
        }
        if tag == "a" {
            if let Some(href) = a("href") {
                let ext = extension(href);
                if IMAGES.contains(&ext.as_str()) {
                    self.add(Some(href), Kind::Image, None, None, None);
                } else if VIDEOS.contains(&ext.as_str()) || STREAMS.contains(&ext.as_str()) {
                    self.add(Some(href), Kind::Video, None, None, None);
                }
            }
        }
        static STYLE_URL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"(?i)url\(\s*['"]?([^)'"]+)"#).unwrap());
        if let Some(style) = a("style") {
            let urls: Vec<String> = STYLE_URL.captures_iter(style).map(|c| c[1].to_string()).collect();
            for u in urls {
                self.add(Some(&u), Kind::Image, None, None, None);
            }
        }
    }
}

fn ext_for_type(content_type: &str) -> &'static str {
    match content_type {
        "image/jpeg" => "jpg",
        "image/png" => "png",
        "image/gif" => "gif",
        "image/webp" => "webp",
        "image/avif" => "avif",
        "image/svg+xml" => "svg",
        "image/bmp" => "bmp",
        "video/mp4" => "mp4",
        "video/webm" => "webm",
        "video/quicktime" => "mov",
        _ => "",
    }
}

pub fn extract_web(url: &str) -> Result<Post, String> {
    let unreadable = "Couldn't read that page. It may be unavailable, blocked or require a login.";
    let r = http::open(url, &[], 20).map_err(|_| unreadable.to_string())?;
    if r.status() >= 400 {
        return Err(unreadable.into());
    }
    let final_url = r.get_url().to_string();
    let content_type = r.content_type().to_lowercase();
    let base = Url::parse(&final_url).map_err(|_| unreadable.to_string())?;
    let mut scan = Scan { base, found: Vec::new() };
    let mut title = String::new();
    if content_type.starts_with("image/") || content_type.starts_with("video/") {
        let kind = if content_type.starts_with("image/") { Kind::Image } else { Kind::Video };
        scan.add(Some(&final_url), kind, None, None, None);
    } else if STREAMS.contains(&extension(&final_url).as_str()) {
        scan.add(Some(&final_url), Kind::Video, None, None, None);
    } else if matches!(content_type.as_str(), "text/html" | "application/xhtml+xml" | "" | "text/plain") {
        let page = {
            use std::io::Read;
            let mut bytes = Vec::new();
            r.into_reader().take(MAX_HTML + 1).read_to_end(&mut bytes).map_err(|_| unreadable.to_string())?;
            if bytes.len() as u64 > MAX_HTML {
                return Err("This page is too large to scan (5 MB limit).".into());
            }
            String::from_utf8_lossy(&bytes).into_owned()
        };
        let doc = Html::parse_document(&page);
        let elements = || doc.tree.nodes().filter_map(ElementRef::wrap);
        if let Some(href) = elements().find(|e| e.value().name() == "base").and_then(|e| e.value().attr("href")) {
            if let Ok(b) = scan.base.join(href) {
                scan.base = b;
            }
        }
        if let Some(t) = elements().find(|e| e.value().name() == "title") {
            title = t.text().collect();
        }
        for el in elements() {
            scan.element(el);
        }
    } else {
        return Err("That URL does not contain a webpage, image or video.".into());
    }

    let headers = vec![("User-Agent".to_string(), BROWSER_UA.to_string()), ("Referer".to_string(), final_url.clone())];
    let mut media: Vec<Media> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    for c in scan.found {
        if !seen.insert(c.url.clone()) {
            continue;
        }
        let mut ext = extension(&c.url);
        let stream = STREAMS.contains(&ext.as_str());
        if !IMAGES.contains(&ext.as_str()) && !VIDEOS.contains(&ext.as_str()) {
            // Extensionless addresses are common on image CDNs.
            let guessed = if c.url == final_url { ext_for_type(&content_type) } else { "" };
            ext = if !guessed.is_empty() {
                guessed.to_string()
            } else if c.kind == Kind::Image {
                "jpg".into()
            } else {
                "mp4".into()
            };
        }
        let mode = if stream { Mode::YtDlp { selector: super::ytdlp::compat_selector(None) } } else { Mode::Direct { url: c.url.clone() } };
        let mut m = Media::new(c.kind, vec![Quality { label: "Original".into(), mode, headers: headers.clone(), ext }]);
        m.thumbnail = if c.kind == Kind::Image { Some(c.url.clone()) } else { c.poster };
        m.thumb_headers = headers.clone();
        m.width = c.width;
        m.height = c.height;
        m.page_url = Some(c.url);
        media.push(m);
        if media.len() >= MAX_ITEMS {
            break;
        }
    }
    if media.is_empty() {
        return Err("No downloadable images or videos found. The page may require login or load its media with JavaScript.".into());
    }
    let title = title.split_whitespace().collect::<Vec<_>>().join(" ");
    let title = if title.is_empty() { super::host(&final_url) } else { title.chars().take(200).collect() };
    let id = format!("{:012x}", fnv64(&final_url) & 0xFFFF_FFFF_FFFF);
    Ok(Post { platform: "web".into(), title, author: None, media, id })
}

fn fnv64(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_media_in_html() {
        let html = r#"<html><head><title> My  Page </title>
            <meta property="og:image" content="/og.jpg"></head><body>
            <img src="a.png" width="10" height="20">
            <img srcset="s.jpg 1x, l.jpg 2x">
            <video poster="p.jpg"><source src="v.mp4"></video>
            <a href="doc.pdf">x</a><a href="clip.webm">y</a>
            <div style="background:url('bg.webp')"></div></body></html>"#;
        let doc = Html::parse_document(html);
        let mut scan = Scan { base: Url::parse("https://e.com/dir/").unwrap(), found: Vec::new() };
        for el in doc.tree.nodes().filter_map(ElementRef::wrap) {
            scan.element(el);
        }
        let urls: Vec<&str> = scan.found.iter().map(|c| c.url.as_str()).collect();
        assert_eq!(
            urls,
            ["https://e.com/og.jpg", "https://e.com/dir/a.png", "https://e.com/dir/l.jpg", "https://e.com/dir/v.mp4", "https://e.com/dir/clip.webm", "https://e.com/dir/bg.webp"]
        );
        let video = scan.found.iter().find(|c| c.url.ends_with("v.mp4")).unwrap();
        assert_eq!(video.poster.as_deref(), Some("https://e.com/dir/p.jpg"));
        assert_eq!(scan.found[1].width, Some(10));
    }
}
