//! Strategy: Snapchat public story / spotlight pages.

use super::{clean_title, direct_video, image, json_str, json_u32, og};
use crate::http;
use crate::model::{Media, Post};
use regex::Regex;
use serde_json::Value;
use std::collections::HashSet;
use std::sync::LazyLock;

struct Found {
    media: Vec<Media>,
    seen: HashSet<String>,
}

impl Found {
    fn add(&mut self, video: bool, url: Option<&str>, thumb: Option<&str>, w: Option<u32>, h: Option<u32>) {
        let Some(url) = url.filter(|u| u.starts_with("http")) else { return };
        if !self.seen.insert(url.split('?').next().unwrap_or(url).to_string()) {
            return;
        }
        if video {
            let mut m = direct_video(url, "Original", thumb.map(str::to_string));
            m.width = w;
            m.height = h;
            self.media.push(m);
        } else {
            self.media.push(image(url, w, h, Some("jpg"), thumb));
        }
    }

    fn add_snap(&mut self, node: &Value) {
        let su = &node["snapUrls"];
        if let Some(url) = json_str(&su["mediaUrl"]) {
            let preview = val(&su["mediaPreviewUrl"]);
            self.add(node["snapMediaType"].as_u64() == Some(1), Some(url), preview, None, None);
        }
    }

    fn walk(&mut self, node: &Value) {
        if self.media.len() >= 60 {
            return;
        }
        match node {
            Value::Object(map) => {
                self.add_snap(node);
                map.values().for_each(|v| self.walk(v));
            }
            Value::Array(list) => list.iter().for_each(|v| self.walk(v)),
            _ => {}
        }
    }
}

fn val(v: &Value) -> Option<&str> {
    json_str(&v["value"]).or_else(|| json_str(v))
}

pub fn strategy(_tools: &crate::tools::Tools, url: &str, platform: &str) -> Result<Option<Post>, String> {
    let page = http::get_page(url)?;
    if page.status != 200 {
        return Ok(None);
    }
    let body = &page.body;
    let mut found = Found { media: Vec::new(), seen: HashSet::new() };

    // 1) Profile / story pages: __NEXT_DATA__ with a snapList.
    static NEXT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"(?s)<script id="__NEXT_DATA__"[^>]*>(.*?)</script>"#).unwrap());
    if let Some(c) = NEXT.captures(body) {
        if let Ok(data) = serde_json::from_str::<Value>(&c[1]) {
            let pp = &data["props"]["pageProps"];
            for snap in pp["story"]["snapList"].as_array().into_iter().flatten() {
                found.add_snap(snap);
            }
            if found.media.is_empty() {
                found.walk(pp); // e.g. highlight pages
            }
        }
    }

    // 2) Spotlight pages: schema.org JSON-LD VideoObject / ImageObject.
    if found.media.is_empty() {
        static LD: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r#"(?s)<script[^>]+application/ld\+json[^>]*>(.*?)</script>"#).unwrap());
        for c in LD.captures_iter(body) {
            let Ok(ld) = serde_json::from_str::<Value>(&c[1]) else { continue };
            let objs = match &ld {
                Value::Array(list) => list.clone(),
                other => vec![other.clone()],
            };
            for obj in objs.iter().filter(|o| o.is_object()) {
                let video = match obj["@type"].as_str() {
                    Some("VideoObject") => true,
                    Some("ImageObject") => false,
                    _ => continue,
                };
                let thumb = match &obj["thumbnailUrl"] {
                    Value::Array(list) => list.first().and_then(json_str),
                    other => val(other),
                };
                found.add(video, json_str(&obj["contentUrl"]), thumb, json_u32(&obj["width"]), json_u32(&obj["height"]));
            }
        }
    }

    if found.media.is_empty() {
        return Ok(None);
    }
    static SID: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"/(?:spotlight/|highlight/|add/|@)([^/?#]+)").unwrap());
    let id = SID.captures(&page.url).map(|c| c[1].chars().take(24).collect()).unwrap_or_else(|| "snap".to_string());
    let title = og(body, "og:title").unwrap_or_else(|| "Snapchat".into());
    Ok(Some(Post { platform: platform.into(), title: clean_title(Some(&title)), author: None, media: found.media, id }))
}
