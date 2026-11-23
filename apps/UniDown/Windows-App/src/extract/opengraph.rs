//! Strategy: OpenGraph tags (last resort, works for many public pages).

use super::{clean_title, direct_video, ext_from_url, image, og, VIDEO_EXTS};
use crate::http;
use crate::model::Post;

pub fn strategy(_tools: &crate::tools::Tools, url: &str, platform: &str) -> Result<Option<Post>, String> {
    let page = http::get_page(url)?;
    if page.status != 200 {
        return Ok(None);
    }
    let body = &page.body;
    let video = og(body, "og:video:secure_url").or_else(|| og(body, "og:video:url")).or_else(|| og(body, "og:video"));
    let image_url = og(body, "og:image")
        .or_else(|| og(body, "twitter:image"))
        // Snapchat's generic logo, shown when the post isn't public on the web.
        .filter(|i| !i.contains("/images/default-preview/"));
    let vtype = og(body, "og:video:type").unwrap_or_default();
    let mut media = Vec::new();
    match &video {
        Some(v)
            if v.starts_with("http")
                && !v.contains("/embed")
                && (vtype.starts_with("video/") || VIDEO_EXTS.contains(&ext_from_url(v, "mp4").as_str())) =>
        {
            media.push(direct_video(v, "Original", image_url.clone()));
        }
        _ => {
            if let Some(i) = image_url.filter(|i| i.starts_with("http")) {
                media.push(image(&i, None, None, None, None));
            }
        }
    }
    if media.is_empty() {
        return Ok(None);
    }
    let title = og(body, "og:title").or_else(|| og(body, "og:description"));
    Ok(Some(Post { platform: platform.into(), title: clean_title(title.as_deref()), author: None, media, id: "media".into() }))
}
