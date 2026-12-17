//! Xtream Codes API client (player_api.php): the account, live channels,
//! movies and series. The big lists are kept on disk so the app starts
//! quickly; Reload fetches them again.

use serde_json::Value;
use std::collections::HashMap;
use std::io::Read;
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::{Duration, SystemTime};

/// Lists older than this are fetched again on start.
const CACHE_MAX_AGE: Duration = Duration::from_secs(12 * 3600);

/// Server address and login, as used in API and stream URLs.
#[derive(Clone, Debug)]
pub struct Creds {
    /// `http://host:port`, no trailing slash.
    pub base: String,
    pub user: String,
    pub pass: String,
}

impl Creds {
    pub fn new(server: &str, user: &str, pass: &str) -> Self {
        Self { base: normalize_server(server), user: user.trim().into(), pass: pass.trim().into() }
    }

    /// Folder for this account's cached lists and guide.
    pub fn cache_dir(&self) -> PathBuf {
        cache_root().join(format!("{:016x}", fnv64(&format!("{}|{}", self.base, self.user))))
    }

    pub fn live_url(&self, id: &str, format: &str) -> String {
        format!("{}/live/{}/{}/{}.{}", self.base, self.user, self.pass, id, format)
    }

    pub fn movie_url(&self, id: &str, ext: &str) -> String {
        format!("{}/movie/{}/{}/{}.{}", self.base, self.user, self.pass, id, ext_or_default(ext))
    }

    pub fn episode_url(&self, id: &str, ext: &str) -> String {
        format!("{}/series/{}/{}/{}.{}", self.base, self.user, self.pass, id, ext_or_default(ext))
    }

    /// A past programme of a channel the provider records. `start` is in the
    /// server's time, as "YYYY-MM-DD:HH-MM".
    pub fn catchup_url(&self, id: &str, start: &str, minutes: i64) -> String {
        format!("{}/timeshift/{}/{}/{}/{}/{}.ts", self.base, self.user, self.pass, minutes.max(1), start, id)
    }

    pub fn xmltv_url(&self) -> String {
        format!("{}/xmltv.php?username={}&password={}", self.base, enc(&self.user), enc(&self.pass))
    }

    fn api(&self, action: Option<&str>, extra: &[(&str, &str)]) -> Result<Value, String> {
        let mut req = agent()
            .get(&format!("{}/player_api.php", self.base))
            .query("username", &self.user)
            .query("password", &self.pass);
        if let Some(action) = action {
            req = req.query("action", action);
        }
        for (k, v) in extra {
            req = req.query(k, v);
        }
        let text = read_body(req.call().map_err(|e| format!("Request failed: {e}"))?)?;
        serde_json::from_str(&text).map_err(|e| format!("Invalid response from server: {e}"))
    }

    /// The raw JSON text of a list action.
    fn api_text(&self, action: &str) -> Result<String, String> {
        let req = agent()
            .get(&format!("{}/player_api.php", self.base))
            .query("username", &self.user)
            .query("password", &self.pass)
            .query("action", action);
        read_body(req.call().map_err(|e| format!("Request failed: {e}"))?)
    }
}

fn ext_or_default(ext: &str) -> &str {
    if ext.trim().is_empty() {
        "mp4"
    } else {
        ext.trim()
    }
}

fn enc(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

pub fn agent() -> &'static ureq::Agent {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    AGENT.get_or_init(|| {
        ureq::AgentBuilder::new()
            .timeout_connect(Duration::from_secs(15))
            .timeout_read(Duration::from_secs(60))
            .user_agent("UNITV/0.2")
            .build()
    })
}

/// The whole body (ureq's `into_string` stops at 10 MB; these lists are bigger).
pub fn read_body(resp: ureq::Response) -> Result<String, String> {
    let mut text = String::new();
    resp.into_reader().read_to_string(&mut text).map_err(|e| format!("Download failed: {e}"))?;
    Ok(text)
}

/// `%LOCALAPPDATA%\UNITV`, for caches that can be thrown away.
pub fn cache_root() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("UNITV")
}

/// FNV-1a: a stable hash for cache file names.
pub fn fnv64(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3))
}

#[derive(Clone, Debug)]
pub struct Category {
    pub id: String,
    pub name: String,
    /// How many items of the list are in it.
    pub count: usize,
}

#[derive(Clone, Debug)]
pub struct LiveStream {
    pub id: String,
    pub num: u32,
    /// As the provider writes it, e.g. "AR: MBC 1 ᴴᴰ".
    pub name: String,
    /// Without the country prefix and quality marks: "MBC 1".
    pub title: String,
    /// "HD", "4K", "RAW"... or empty.
    pub quality: String,
    pub name_lc: String,
    pub category_id: String,
    pub icon: String,
    /// Key into the TV guide.
    pub epg_id: String,
    /// Days of past programmes the provider keeps (0 = no catch-up).
    pub archive_days: u32,
    pub added: i64,
}

#[derive(Clone, Debug)]
pub struct Movie {
    pub id: String,
    pub title: String,
    pub year: String,
    pub name_lc: String,
    pub category_id: String,
    pub poster: String,
    /// Out of 10 (0 = unknown).
    pub rating: f32,
    pub added: i64,
    pub ext: String,
    pub is_4k: bool,
    pub trailer: String,
}

#[derive(Clone, Debug)]
pub struct Series {
    pub id: String,
    pub title: String,
    pub year: String,
    pub name_lc: String,
    pub category_id: String,
    pub cover: String,
    pub backdrop: String,
    pub plot: String,
    pub genre: String,
    pub rating: f32,
    pub last_modified: i64,
    pub trailer: String,
}

#[derive(Default)]
pub struct Catalog {
    pub live_categories: Vec<Category>,
    pub movie_categories: Vec<Category>,
    pub series_categories: Vec<Category>,
    pub live: Vec<LiveStream>,
    pub movies: Vec<Movie>,
    pub series: Vec<Series>,
    pub summary: String,
    pub live_index: HashMap<String, usize>,
    pub movie_index: HashMap<String, usize>,
    pub series_index: HashMap<String, usize>,
}

impl Catalog {
    pub fn live(&self, id: &str) -> Option<&LiveStream> {
        self.live_index.get(id).map(|&i| &self.live[i])
    }

    pub fn movie(&self, id: &str) -> Option<&Movie> {
        self.movie_index.get(id).map(|&i| &self.movies[i])
    }

    pub fn series(&self, id: &str) -> Option<&Series> {
        self.series_index.get(id).map(|&i| &self.series[i])
    }

    pub fn movie_category(&self, id: &str) -> &str {
        category_name(&self.movie_categories, id)
    }

    pub fn live_category(&self, id: &str) -> &str {
        category_name(&self.live_categories, id)
    }
}

fn category_name<'a>(cats: &'a [Category], id: &str) -> &'a str {
    cats.iter().find(|c| c.id == id).map_or("", |c| c.name.as_str())
}

/// Turns user input like `example.com:8080/`, or a pasted
/// `http://host/get.php?...` link, into `http://host:port`.
pub fn normalize_server(input: &str) -> String {
    let mut s = input.trim().to_string();
    for marker in ["/player_api.php", "/get.php", "/live/"] {
        if let Some(pos) = s.find(marker) {
            s.truncate(pos);
        }
    }
    let s = s.trim_end_matches('/');
    if s.starts_with("http://") || s.starts_with("https://") {
        s.to_string()
    } else {
        format!("http://{s}")
    }
}

fn val_str(v: Option<&Value>) -> String {
    match v {
        Some(Value::String(s)) => s.trim().to_string(),
        Some(Value::Number(n)) => n.to_string(),
        _ => String::new(),
    }
}

fn val_f32(v: Option<&Value>) -> f32 {
    match v {
        Some(Value::Number(n)) => n.as_f64().unwrap_or(0.0) as f32,
        Some(Value::String(s)) => s.trim().parse().unwrap_or(0.0),
        _ => 0.0,
    }
}

fn val_i64(v: Option<&Value>) -> i64 {
    match v {
        Some(Value::Number(n)) => n.as_i64().unwrap_or(0),
        Some(Value::String(s)) => s.trim().parse().unwrap_or(0),
        _ => 0,
    }
}

const LISTS: [&str; 6] = [
    "get_live_categories",
    "get_live_streams",
    "get_vod_categories",
    "get_vod_streams",
    "get_series_categories",
    "get_series",
];

/// Logs in, then loads the six lists: from disk when they are recent (and
/// `force` is off), otherwise from the server in parallel. If the server
/// can't be reached, older lists on disk are used.
pub fn fetch_catalog(creds: &Creds, force: bool) -> Result<Catalog, String> {
    let dir = creds.cache_dir();
    let login = login(creds);
    let offline = match &login {
        Ok(_) => false,
        Err(e) if LISTS.iter().all(|a| dir.join(format!("{a}.json")).is_file()) => {
            eprintln!("login failed, using cached lists: {e}");
            true
        }
        Err(e) => return Err(e.clone()),
    };
    let _ = std::fs::create_dir_all(&dir);
    let texts: Vec<Result<String, String>> = std::thread::scope(|s| {
        let jobs: Vec<_> = LISTS
            .iter()
            .map(|&action| {
                let dir = &dir;
                s.spawn(move || {
                    let file = dir.join(format!("{action}.json"));
                    let fresh = std::fs::metadata(&file)
                        .and_then(|m| m.modified())
                        .ok()
                        .and_then(|t| SystemTime::now().duration_since(t).ok())
                        .is_some_and(|age| age < CACHE_MAX_AGE);
                    if offline || (fresh && !force) {
                        if let Ok(text) = std::fs::read_to_string(&file) {
                            return Ok(text);
                        }
                    }
                    let text = creds.api_text(action)?;
                    let _ = std::fs::write(&file, &text);
                    Ok(text)
                })
            })
            .collect();
        jobs.into_iter().map(|j| j.join().unwrap_or_else(|_| Err("Worker crashed".into()))).collect()
    });
    let mut values = Vec::new();
    for (text, action) in texts.into_iter().zip(LISTS) {
        let text = text?;
        let v: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
        values.push(v.as_array().cloned().unwrap_or_else(|| {
            eprintln!("{action}: not a list");
            Vec::new()
        }));
    }
    let mut cat = Catalog {
        live_categories: parse_categories(&values[0]),
        live: values[1].iter().filter_map(parse_live).collect(),
        movie_categories: parse_categories(&values[2]),
        movies: values[3].iter().filter_map(parse_movie).collect(),
        series_categories: parse_categories(&values[4]),
        series: values[5].iter().filter_map(parse_series).collect(),
        ..Default::default()
    };
    cat.live.sort_by_key(|s| s.num);
    count(&mut cat.live_categories, cat.live.iter().map(|s| &s.category_id));
    count(&mut cat.movie_categories, cat.movies.iter().map(|s| &s.category_id));
    count(&mut cat.series_categories, cat.series.iter().map(|s| &s.category_id));
    cat.live_index = cat.live.iter().enumerate().map(|(i, s)| (s.id.clone(), i)).collect();
    cat.movie_index = cat.movies.iter().enumerate().map(|(i, s)| (s.id.clone(), i)).collect();
    cat.series_index = cat.series.iter().enumerate().map(|(i, s)| (s.id.clone(), i)).collect();
    let counts = format!(
        "{} channels · {} movies · {} series",
        group(cat.live.len()),
        group(cat.movies.len()),
        group(cat.series.len())
    );
    cat.summary = match login {
        Ok(account) if !account.is_empty() => format!("{counts} · {account}"),
        Ok(_) => counts,
        Err(_) => format!("Offline, showing saved lists · {counts}"),
    };
    Ok(cat)
}

/// Checks the login; returns a short account note ("max 1 connection").
fn login(creds: &Creds) -> Result<String, String> {
    let info = creds.api(None, &[])?;
    let user_info = info
        .get("user_info")
        .ok_or("Server did not return account info. Is this an Xtream Codes server?")?;
    if val_str(user_info.get("auth")) != "1" {
        return Err("Login failed: check your username and password.".into());
    }
    let status = val_str(user_info.get("status"));
    if !status.is_empty() && status != "Active" {
        return Err(format!("Account {status}."));
    }
    Ok(match val_str(user_info.get("max_connections")).as_str() {
        "" => String::new(),
        "1" => "max 1 connection".into(),
        n => format!("max {n} connections"),
    })
}

/// 31174 -> "31,174".
pub fn group(n: usize) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

fn count<'a>(cats: &mut [Category], ids: impl Iterator<Item = &'a String>) {
    let mut n: HashMap<&str, usize> = HashMap::new();
    for id in ids {
        *n.entry(id.as_str()).or_default() += 1;
    }
    for c in cats {
        c.count = n.get(c.id.as_str()).copied().unwrap_or(0);
    }
}

fn parse_categories(arr: &[Value]) -> Vec<Category> {
    arr.iter()
        .map(|c| Category {
            id: val_str(c.get("category_id")),
            name: clean_spaces(&val_str(c.get("category_name"))),
            count: 0,
        })
        .filter(|c| !c.id.is_empty())
        .collect()
}

fn parse_live(s: &Value) -> Option<LiveStream> {
    let id = val_str(s.get("stream_id"));
    if id.is_empty() {
        return None;
    }
    let name = clean_spaces(&val_str(s.get("name")));
    let (title, quality) = channel_title(&name);
    Some(LiveStream {
        num: val_i64(s.get("num")).max(0) as u32,
        name_lc: name.to_lowercase(),
        title,
        quality,
        name,
        id,
        category_id: val_str(s.get("category_id")),
        icon: val_str(s.get("stream_icon")),
        epg_id: val_str(s.get("epg_channel_id")),
        archive_days: if val_i64(s.get("tv_archive")) == 1 { val_i64(s.get("tv_archive_duration")).max(1) as u32 } else { 0 },
        added: val_i64(s.get("added")),
    })
}

fn parse_movie(s: &Value) -> Option<Movie> {
    let id = val_str(s.get("stream_id"));
    if id.is_empty() {
        return None;
    }
    let name = clean_spaces(&val_str(s.get("name")));
    let (prefix, rest) = split_prefix(&name);
    let (title, year) = split_year(rest);
    let mut rating = val_f32(s.get("rating"));
    if rating <= 0.0 {
        rating = val_f32(s.get("rating_5based")) * 2.0;
    }
    Some(Movie {
        name_lc: name.to_lowercase(),
        is_4k: prefix.contains("4K") || name.contains("4K") || name.contains("UHD"),
        title,
        year,
        id,
        category_id: val_str(s.get("category_id")),
        poster: val_str(s.get("stream_icon")),
        rating,
        added: val_i64(s.get("added")),
        ext: val_str(s.get("container_extension")),
        trailer: val_str(s.get("trailer")),
    })
}

fn parse_series(s: &Value) -> Option<Series> {
    let id = val_str(s.get("series_id"));
    if id.is_empty() {
        return None;
    }
    let name = clean_spaces(&val_str(s.get("name")));
    let (_, rest) = split_prefix(&name);
    let (title, mut year) = split_year(rest);
    if year.is_empty() {
        year = val_str(s.get("releaseDate")).chars().take(4).collect();
    }
    let mut rating = val_f32(s.get("rating"));
    if rating <= 0.0 {
        rating = val_f32(s.get("rating_5based")) * 2.0;
    }
    let backdrop = match s.get("backdrop_path") {
        Some(Value::Array(a)) => a.iter().find_map(|v| v.as_str().filter(|s| !s.is_empty())).unwrap_or("").to_string(),
        v => val_str(v),
    };
    Some(Series {
        name_lc: name.to_lowercase(),
        title,
        year,
        id,
        category_id: val_str(s.get("category_id")),
        cover: val_str(s.get("cover")),
        backdrop,
        plot: val_str(s.get("plot")),
        genre: val_str(s.get("genre")),
        rating,
        last_modified: val_i64(s.get("last_modified")),
        trailer: val_str(s.get("youtube_trailer")),
    })
}

fn clean_spaces(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// "AR-EG: Name" -> ("AR-EG", "Name"). Only short, uppercase prefixes count.
pub fn split_prefix(name: &str) -> (&str, &str) {
    if let Some(pos) = name.find(": ") {
        let prefix = &name[..pos];
        let looks_like_tag = prefix.len() <= 10
            && !prefix.is_empty()
            && prefix.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || matches!(c, '-' | '|' | '_' | ' '));
        if looks_like_tag {
            return (prefix, name[pos + 2..].trim());
        }
    }
    ("", name)
}

/// "Salt (2010)" -> ("Salt", "2010").
fn split_year(s: &str) -> (String, String) {
    let bytes = s.as_bytes();
    for i in (0..bytes.len().saturating_sub(5)).rev() {
        if bytes[i] == b'(' && bytes[i + 5] == b')' && bytes[i + 1..i + 5].iter().all(u8::is_ascii_digit) {
            let year = &s[i + 1..i + 5];
            if year.starts_with("19") || year.starts_with("20") {
                let title = format!("{} {}", s[..i].trim(), s[i + 6..].trim());
                return (clean_spaces(&title), year.to_string());
            }
        }
    }
    (s.to_string(), String::new())
}

/// Small capital / superscript letters providers use for quality marks.
fn unsuper(c: char) -> Option<char> {
    Some(match c {
        'ᴬ' => 'A', 'ᴮ' => 'B', 'ᴰ' => 'D', 'ᴱ' => 'E', 'ᴳ' => 'G', 'ᴴ' => 'H', 'ᴵ' => 'I', 'ᴶ' => 'J',
        'ᴷ' => 'K', 'ᴸ' => 'L', 'ᴹ' => 'M', 'ᴺ' => 'N', 'ᴼ' => 'O', 'ᴾ' => 'P', 'ᴿ' => 'R', 'ᵀ' => 'T',
        'ᵁ' => 'U', 'ⱽ' => 'V', 'ᵂ' => 'W', 'ˢ' => 'S', 'ᶠ' => 'F', 'ᶜ' => 'C', 'ˣ' => 'X', 'ʸ' => 'Y',
        '⁰' => '0', '¹' => '1', '²' => '2', '³' => '3', '⁴' => '4', '⁵' => '5', '⁶' => '6', '⁷' => '7',
        '⁸' => '8', '⁹' => '9', 'ᵖ' => 'P', 'ˡ' => 'L', 'ʰ' => 'H', 'ᵈ' => 'D', 'ᵏ' => 'K',
        _ => return None,
    })
}

/// "AR: MBC 1 ᴴᴰ" -> ("MBC 1", "HD"). Quality marks are the superscript
/// words and trailing HD / FHD / 4K style words.
pub fn channel_title(name: &str) -> (String, String) {
    let (_, rest) = split_prefix(name);
    let mut words: Vec<String> = Vec::new();
    let mut marks: Vec<String> = Vec::new();
    for word in rest.split_whitespace() {
        let sup: String = word.chars().filter_map(unsuper).collect();
        if !sup.is_empty() && sup.chars().count() * 2 >= word.chars().count() {
            marks.push(sup);
        } else {
            words.push(word.chars().filter(|c| unsuper(*c).is_none()).collect());
        }
    }
    while let Some(last) = words.last() {
        let up = last.to_uppercase();
        if matches!(up.as_str(), "HD" | "FHD" | "UHD" | "4K" | "SD" | "HEVC" | "H265" | "RAW" | "LQ" | "60FPS") {
            marks.push(up);
            words.pop();
        } else {
            break;
        }
    }
    let mut quality: Vec<&str> = Vec::new();
    for m in &marks {
        let q = match m.as_str() {
            m if m.contains("4K") || m.contains("UHD") => "4K",
            m if m.contains("FHD") => "FHD",
            m if m.contains("HD") => "HD",
            m if m.contains("SD") || m.contains("LQ") => "SD",
            m if m.contains("RAW") => "RAW",
            _ => continue,
        };
        if !quality.contains(&q) {
            quality.push(q);
        }
    }
    let title = words.join(" ");
    let title = if title.trim().is_empty() { rest.to_string() } else { title };
    (title, quality.join(" · "))
}

#[derive(Clone, Debug, Default)]
pub struct VodInfo {
    pub plot: String,
    pub genre: String,
    pub duration_secs: u32,
    pub backdrop: String,
    pub trailer: String,
    pub cast: String,
    pub ext: String,
}

pub fn fetch_vod_info(creds: &Creds, id: &str) -> Result<VodInfo, String> {
    let v = creds.api(Some("get_vod_info"), &[("vod_id", id)])?;
    let info = v.get("info").cloned().unwrap_or(Value::Null);
    let backdrop = match info.get("backdrop_path") {
        Some(Value::Array(a)) => a.iter().find_map(|v| v.as_str().filter(|s| !s.is_empty())).unwrap_or("").to_string(),
        v => val_str(v),
    };
    let mut duration_secs = val_i64(info.get("duration_secs")) as u32;
    if duration_secs == 0 {
        duration_secs = val_i64(info.get("episode_run_time")) as u32 * 60;
    }
    let plot = Some(val_str(info.get("plot"))).filter(|s| !s.is_empty()).unwrap_or_else(|| val_str(info.get("description")));
    Ok(VodInfo {
        plot,
        genre: val_str(info.get("genre")),
        duration_secs,
        backdrop,
        trailer: val_str(info.get("youtube_trailer")),
        cast: Some(val_str(info.get("cast"))).filter(|s| !s.is_empty()).unwrap_or_else(|| val_str(info.get("actors"))),
        ext: val_str(v.get("movie_data").and_then(|m| m.get("container_extension"))),
    })
}

#[derive(Clone, Debug)]
pub struct Episode {
    pub id: String,
    pub season: u32,
    pub num: u32,
    pub title: String,
    pub ext: String,
    pub duration_secs: u32,
    pub plot: String,
    pub image: String,
}

#[derive(Clone, Debug, Default)]
pub struct SeriesInfo {
    /// Seasons in order, each with its episodes in order.
    pub seasons: Vec<(u32, Vec<Episode>)>,
}

impl SeriesInfo {
    pub fn episode(&self, id: &str) -> Option<&Episode> {
        self.seasons.iter().flat_map(|(_, eps)| eps).find(|e| e.id == id)
    }

    /// The episode after `id`, moving on to the next season.
    pub fn next_after(&self, id: &str) -> Option<&Episode> {
        let all: Vec<&Episode> = self.seasons.iter().flat_map(|(_, eps)| eps).collect();
        let i = all.iter().position(|e| e.id == id)?;
        all.get(i + 1).copied()
    }

    /// The episode before `id`, going back into the previous season.
    pub fn before(&self, id: &str) -> Option<&Episode> {
        let all: Vec<&Episode> = self.seasons.iter().flat_map(|(_, eps)| eps).collect();
        let i = all.iter().position(|e| e.id == id)?;
        i.checked_sub(1).map(|i| all[i])
    }

    pub fn first(&self) -> Option<&Episode> {
        self.seasons.iter().flat_map(|(_, eps)| eps).next()
    }
}

pub fn fetch_series_info(creds: &Creds, id: &str) -> Result<SeriesInfo, String> {
    let v = creds.api(Some("get_series_info"), &[("series_id", id)])?;
    let mut seasons: Vec<(u32, Vec<Episode>)> = Vec::new();
    let mut add = |season: u32, list: &[Value]| {
        let mut eps: Vec<Episode> = list
            .iter()
            .filter_map(|e| {
                let id = val_str(e.get("id"));
                if id.is_empty() {
                    return None;
                }
                let info = e.get("info").cloned().unwrap_or(Value::Null);
                let num = val_i64(e.get("episode_num")).max(0) as u32;
                Some(Episode {
                    id,
                    season: val_i64(e.get("season")).max(0) as u32,
                    num,
                    title: episode_title(&val_str(e.get("title")), num),
                    ext: val_str(e.get("container_extension")),
                    duration_secs: val_i64(info.get("duration_secs")).max(0) as u32,
                    plot: val_str(info.get("plot")),
                    image: val_str(info.get("movie_image")),
                })
            })
            .collect();
        eps.sort_by_key(|e| e.num);
        for e in &mut eps {
            if e.season == 0 {
                e.season = season;
            }
        }
        if !eps.is_empty() {
            seasons.push((season, eps));
        }
    };
    match v.get("episodes") {
        Some(Value::Object(map)) => {
            for (k, list) in map {
                if let Some(list) = list.as_array() {
                    add(k.trim().parse().unwrap_or(0), list);
                }
            }
        }
        // Some servers send a list of seasons, each a list of episodes.
        Some(Value::Array(arr)) => {
            for (i, list) in arr.iter().enumerate() {
                if let Some(list) = list.as_array() {
                    let season = list.first().map(|e| val_i64(e.get("season"))).filter(|&s| s > 0).unwrap_or(i as i64 + 1);
                    add(season as u32, list);
                }
            }
        }
        _ => {}
    }
    seasons.sort_by_key(|(s, _)| *s);
    Ok(SeriesInfo { seasons })
}

/// "Show (2016) - S01E01 - Frightened Corpse" -> "Frightened Corpse".
fn episode_title(raw: &str, num: u32) -> String {
    let parts: Vec<&str> = raw.split(" - ").collect();
    if let Some(i) = parts.iter().position(|p| is_episode_code(p.trim())) {
        let rest = parts[i + 1..].join(" - ");
        if !rest.trim().is_empty() {
            return rest.trim().to_string();
        }
        return format!("Episode {num}");
    }
    if raw.trim().is_empty() {
        format!("Episode {num}")
    } else {
        raw.trim().to_string()
    }
}

fn is_episode_code(s: &str) -> bool {
    let up = s.to_uppercase();
    let b = up.as_bytes();
    b.len() >= 4 && b[0] == b'S' && b.contains(&b'E') && b[1].is_ascii_digit()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn channel_names_are_cleaned() {
        assert_eq!(channel_title("AR: MBC 1 ᴴᴰ"), ("MBC 1".into(), "HD".into()));
        assert_eq!(channel_title("F: THAMANYA 1 SPORT HD"), ("THAMANYA 1 SPORT".into(), "HD".into()));
        assert_eq!(channel_title("AR: MBC 1 ᴿᴬᵂ"), ("MBC 1".into(), "RAW".into()));
        assert_eq!(channel_title("Al Jazeera"), ("Al Jazeera".into(), "".into()));
        assert_eq!(channel_title("###### RELAX ᴿᴬᵂ ######").0, "###### RELAX ######");
    }

    #[test]
    fn movie_names_are_split() {
        let (p, rest) = split_prefix("4K-TR: Ajan Salt (2010)");
        assert_eq!(p, "4K-TR");
        assert_eq!(split_year(rest), ("Ajan Salt".into(), "2010".into()));
        assert_eq!(split_prefix("Mission: Impossible"), ("", "Mission: Impossible"));
    }

    #[test]
    fn episode_titles() {
        assert_eq!(episode_title("KU: Kabaneri (2016) - S01E01 - Frightened Corpse", 1), "Frightened Corpse");
        assert_eq!(episode_title("Show - S02E03", 3), "Episode 3");
        assert_eq!(episode_title("", 4), "Episode 4");
    }

    #[test]
    fn thousands() {
        assert_eq!(group(31174), "31,174");
        assert_eq!(group(999), "999");
    }
}

/// For tests: the live channels of an account's cached lists in `dir`.
#[cfg(test)]
pub(crate) fn live_from_cache(dir: &std::path::Path) -> Catalog {
    let read = |name: &str| -> Vec<Value> {
        let text = std::fs::read_to_string(dir.join(format!("{name}.json"))).unwrap_or_default();
        serde_json::from_str::<Value>(&text).ok().and_then(|v| v.as_array().cloned()).unwrap_or_default()
    };
    let mut cat = Catalog {
        live_categories: parse_categories(&read("get_live_categories")),
        live: read("get_live_streams").iter().filter_map(parse_live).collect(),
        ..Default::default()
    };
    cat.live.sort_by_key(|s| s.num);
    cat.live_index = cat.live.iter().enumerate().map(|(i, s)| (s.id.clone(), i)).collect();
    cat
}
