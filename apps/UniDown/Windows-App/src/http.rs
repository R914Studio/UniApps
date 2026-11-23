//! A small blocking HTTP client that looks like a normal browser.

use crate::model::Headers;
use std::io::Read;
use std::time::Duration;

pub const BROWSER_UA: &str =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0.0.0 Safari/537.36";

pub fn browser_headers() -> Headers {
    vec![("User-Agent".into(), BROWSER_UA.into())]
}

fn agent(timeout: Duration) -> ureq::Agent {
    ureq::AgentBuilder::new()
        .redirects(8)
        .timeout_connect(Duration::from_secs(20))
        .timeout_read(timeout)
        .build()
}

pub struct Page {
    pub status: u16,
    /// The address after redirects.
    pub url: String,
    pub body: String,
}

/// Starts a GET request; any status code counts as a response.
pub fn open(url: &str, headers: &[(String, String)], timeout_secs: u64) -> Result<ureq::Response, String> {
    let mut req = agent(Duration::from_secs(timeout_secs)).get(url);
    let mut has_ua = false;
    for (k, v) in headers {
        has_ua |= k.eq_ignore_ascii_case("user-agent");
        req = req.set(k, v);
    }
    if !has_ua {
        req = req.set("User-Agent", BROWSER_UA);
    }
    req = req.set("Accept-Language", "en-US,en;q=0.9");
    match req.call() {
        Ok(r) => Ok(r),
        Err(ureq::Error::Status(_, r)) => Ok(r),
        Err(e) => Err(e.to_string()),
    }
}

/// Reads a whole page as text (at most `limit` bytes).
pub fn get_text(url: &str, headers: &[(String, String)], limit: u64) -> Result<Page, String> {
    let r = open(url, headers, 20)?;
    let status = r.status();
    let final_url = r.get_url().to_string();
    let mut bytes = Vec::new();
    r.into_reader().take(limit + 1).read_to_end(&mut bytes).map_err(|e| e.to_string())?;
    if bytes.len() as u64 > limit {
        return Err("too large".into());
    }
    Ok(Page { status, url: final_url, body: String::from_utf8_lossy(&bytes).into_owned() })
}

pub fn get_page(url: &str) -> Result<Page, String> {
    get_text(url, &browser_headers(), 10 * 1024 * 1024)
}

/// Reads a whole response as bytes (at most `limit`), failing on HTTP errors.
pub fn get_bytes(url: &str, headers: &[(String, String)], limit: u64) -> Result<Vec<u8>, String> {
    let r = open(url, headers, 30)?;
    if r.status() >= 400 {
        return Err(format!("HTTP {}", r.status()));
    }
    let mut bytes = Vec::new();
    r.into_reader().take(limit).read_to_end(&mut bytes).map_err(|e| e.to_string())?;
    Ok(bytes)
}
