//! Strategy: the FxTwitter public API (X / Twitter, no login needed).

use super::{clean_title, host, image, json_str, json_u32};
use crate::http::{self, browser_headers};
use crate::model::{Kind, Media, Mode, Post, Quality};
use regex::Regex;
use serde_json::Value;
use std::sync::LazyLock;

pub fn strategy(_tools: &crate::tools::Tools, url: &str, platform: &str) -> Result<Option<Post>, String> {
    let mut url = url.to_string();
    if host(&url) == "t.co" {
        url = http::open(&url, &browser_headers(), 20)?.get_url().to_string();
    }
    static STATUS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"/status(?:es)?/(\d+)").unwrap());
    let Some(c) = STATUS.captures(&url) else { return Ok(None) };
    let tweet_id = c[1].to_string();
    let page = http::get_page(&format!("https://api.fxtwitter.com/status/{tweet_id}"))?;
    if page.status != 200 {
        return Ok(None);
    }
    let data: Value = serde_json::from_str(&page.body).map_err(|e| e.to_string())?;
    let tweet = &data["tweet"];

    static FORMAT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\.(jpg|jpeg|png|webp)$").unwrap());
    static SIZE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"/(\d+)x(\d+)/").unwrap());
    let mut media: Vec<Media> = Vec::new();
    for item in tweet["media"]["all"].as_array().into_iter().flatten() {
        let Some(murl) = json_str(&item["url"]) else { continue };
        match json_str(&item["type"]).unwrap_or("") {
            "photo" => {
                let orig = murl.split('?').next().unwrap_or(murl);
                let (full, ext) = match FORMAT.captures(orig) {
                    Some(c) => {
                        let base = &orig[..orig.len() - c[0].len()];
                        (format!("{base}?format={}&name=orig", &c[1]), c[1].to_string())
                    }
                    None => (murl.to_string(), "jpg".to_string()),
                };
                media.push(image(&full, json_u32(&item["width"]), json_u32(&item["height"]), Some(&ext), Some(murl)));
            }
            "video" | "gif" => {
                let list = item["formats"].as_array().or_else(|| item["variants"].as_array()).cloned().unwrap_or_default();
                let mut variants: Vec<&Value> = list
                    .iter()
                    .filter(|v| v["container"].as_str() == Some("mp4") || v["url"].as_str().is_some_and(|u| u.contains(".mp4")))
                    .collect();
                variants.sort_by(|a, b| b["bitrate"].as_f64().unwrap_or(0.0).total_cmp(&a["bitrate"].as_f64().unwrap_or(0.0)));
                let mut qualities: Vec<Quality> = Vec::new();
                for v in variants {
                    let vurl = v["url"].as_str().unwrap_or("");
                    let label = match SIZE.captures(vurl) {
                        Some(c) => format!("{}p", c[1].parse::<u32>().unwrap_or(0).min(c[2].parse::<u32>().unwrap_or(0))),
                        None => format!("{} kbps", v["bitrate"].as_f64().unwrap_or(0.0) as u64 / 1000),
                    };
                    if vurl.is_empty() || qualities.iter().any(|q| q.label == label) {
                        continue;
                    }
                    qualities.push(Quality { label, mode: Mode::Direct { url: vurl.into() }, headers: browser_headers(), ext: "mp4".into() });
                }
                if qualities.is_empty() {
                    qualities.push(Quality { label: "Best".into(), mode: Mode::Direct { url: murl.into() }, headers: browser_headers(), ext: "mp4".into() });
                } else {
                    qualities[0].label = format!("Best ({})", qualities[0].label);
                }
                let mut m = Media::new(Kind::Video, qualities);
                m.thumbnail = json_str(&item["thumbnail_url"]).map(str::to_string);
                m.thumb_headers = browser_headers();
                m.width = json_u32(&item["width"]);
                m.height = json_u32(&item["height"]);
                m.duration = item["duration"].as_f64();
                media.push(m);
            }
            _ => {}
        }
    }
    if media.is_empty() {
        return Ok(None);
    }
    let author = json_str(&tweet["author"]["screen_name"]).map(|a| format!("@{a}"));
    Ok(Some(Post { platform: platform.into(), title: clean_title(json_str(&tweet["text"])), author, media, id: tweet_id }))
}
