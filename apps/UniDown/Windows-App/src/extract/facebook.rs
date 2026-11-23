//! Strategy: Facebook post pages (group posts, /posts/ links). yt-dlp can't
//! read public group posts and gallery-dl doesn't support them, so this reads
//! the post page, finds the post's own photos and videos, and hands each one to
//! the strategies that handle single photo / video links.

use super::{clean_title, gallerydl, image, og, ytdlp};
use crate::http::{self, BROWSER_UA};
use crate::model::{Media, Post};
use crate::tools::Tools;
use regex::{Regex, RegexBuilder};
use std::sync::LazyLock;
use url::Url;

/// Facebook answers 400 to requests that don't look like a real browser navigation.
fn nav_headers() -> Vec<(String, String)> {
    [
        ("User-Agent", BROWSER_UA),
        ("Accept", "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8"),
        ("Sec-Fetch-Dest", "document"),
        ("Sec-Fetch-Mode", "navigate"),
        ("Sec-Fetch-Site", "none"),
        ("Sec-Fetch-User", "?1"),
        ("Upgrade-Insecure-Requests", "1"),
    ]
    .iter()
    .map(|(k, v)| (k.to_string(), v.to_string()))
    .collect()
}

fn json_str(s: &str) -> String {
    serde_json::from_str::<String>(&format!("\"{s}\"")).unwrap_or_else(|_| s.replace("\\/", "/"))
}

fn unique(list: impl Iterator<Item = String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for id in list {
        if !out.contains(&id) {
            out.push(id);
        }
    }
    out
}

pub fn strategy(tools: &Tools, url: &str, platform: &str) -> Result<Option<Post>, String> {
    let Ok(parsed) = Url::parse(url) else { return Ok(None) };
    static PATH_ID: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"/(?:permalink|posts)/(\d+)").unwrap());
    static QUERY_ID: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?:story_fbid|multi_permalinks)=(\d+)").unwrap());
    let post_id = PATH_ID
        .captures(parsed.path())
        .or_else(|| QUERY_ID.captures(parsed.query().unwrap_or("")))
        .map(|c| c[1].to_string());
    let Some(post_id) = post_id else { return Ok(None) };
    let page = http::get_text(&format!("https://www.facebook.com{}", parsed.path()), &nav_headers(), 20 << 20)?;
    if page.status != 200 {
        return Ok(None);
    }
    let body = &page.body;

    // The post's own photos link to photo.php?fbid=<photo>&set=gm.<post> (or
    // pcb.<post> for multi-photo posts); photos in comments don't.
    let own_photo = Regex::new(&format!(r"photo\.php\?fbid=(\d+)&(?:amp;)?set=(?:gm|pcb)\.{post_id}\b")).unwrap();
    let mut photo_ids = unique(own_photo.captures_iter(body).map(|c| c[1].to_string()));
    static VIDEO: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r#""__typename":"Video"(?:,"__is\w+":"Video")?,"id":"(\d+)""#).unwrap());
    let video_ids = unique(VIDEO.captures_iter(body).map(|c| c[1].to_string()));
    if photo_ids.is_empty() && video_ids.is_empty() {
        // e.g. single-photo posts without a set= link: use the attachment ids.
        static PHOTO: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r#""media":\{"__typename":"Photo"(?:,"__is\w+":"Photo")?,"id":"(\d+)""#).unwrap());
        photo_ids = unique(PHOTO.captures_iter(body).map(|c| c[1].to_string()));
    }
    // Preview images by photo id, used if the full-size lookup fails.
    static PREVIEW: LazyLock<Regex> = LazyLock::new(|| {
        RegexBuilder::new(r#""id":"(\d+)"[^{}]{0,2000}?"photo_image":\{"uri":"([^"]+)""#)
            .size_limit(64 << 20)
            .build()
            .unwrap()
    });
    let previews: Vec<(String, String)> = PREVIEW.captures_iter(body).map(|c| (c[1].to_string(), json_str(&c[2]))).collect();
    let preview = |id: &str| previews.iter().rev().find(|(p, _)| p == id).map(|(_, u)| u.clone());
    let fallback = og(body, "og:image");

    let mut media: Vec<Media> = Vec::new();
    let (mut title, mut author): (Option<String>, Option<String>) = (None, None);
    for pid in photo_ids.iter().take(60) {
        let res = gallerydl::strategy(tools, &format!("https://www.facebook.com/photo.php?fbid={pid}"), platform).ok().flatten();
        match res {
            Some(res) if !res.media.is_empty() => {
                media.extend(res.media);
                title = title.or(Some(res.title));
                author = author.or(res.author);
            }
            _ => {
                let p = preview(pid).or_else(|| (photo_ids.len() == 1).then(|| fallback.clone()).flatten());
                if let Some(p) = p {
                    media.push(image(&p, None, None, Some("jpg"), None));
                }
            }
        }
    }
    for vid in video_ids.iter().take(10) {
        if let Ok(Some(res)) = ytdlp::strategy(tools, &format!("https://www.facebook.com/watch/?v={vid}"), platform) {
            media.extend(res.media);
            title = title.or(Some(res.title));
            author = author.or(res.author);
        }
    }
    if media.is_empty() {
        return Ok(None);
    }
    if title.as_deref().is_none_or(|t| t == "Untitled post" || t.starts_with("Photos from ")) {
        static MESSAGE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#""message":\{"text":"((?:[^"\\]|\\.)*)""#).unwrap());
        if let Some(c) = MESSAGE.captures(body) {
            title = Some(json_str(&c[1]));
        }
    }
    let title = title.or_else(|| og(body, "og:title"));
    Ok(Some(Post { platform: platform.into(), title: clean_title(title.as_deref()), author, media, id: post_id }))
}
