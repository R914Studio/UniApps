//! The TV guide: the provider's whole XMLTV file (xmltv.php), downloaded in
//! the background, kept on disk for a few hours and looked up per channel.

use crate::xtream::{agent, Creds};
use quick_xml::events::Event;
use std::collections::HashMap;
use std::io::Read;
use std::time::{Duration, SystemTime};

/// The guide on disk is used again for this long.
const CACHE_MAX_AGE: Duration = Duration::from_secs(6 * 3600);
/// Programmes that ended longer ago than this are dropped while parsing.
const KEEP_PAST_SECS: i64 = 8 * 86400;

#[derive(Clone, Debug)]
pub struct Programme {
    /// Unix seconds.
    pub start: i64,
    pub stop: i64,
    pub title: String,
    pub desc: String,
    /// Start in the server's own time, as catch-up URLs want it: "YYYY-MM-DD:HH-MM".
    pub start_server: String,
}

impl Programme {
    pub fn minutes(&self) -> i64 {
        (self.stop - self.start + 59) / 60
    }
}

#[derive(Default)]
pub struct Guide {
    /// Programmes per channel id (lowercase), sorted by start.
    by_channel: HashMap<String, Vec<Programme>>,
}

impl Guide {
    pub fn programmes(&self, epg_id: &str) -> &[Programme] {
        if epg_id.is_empty() {
            return &[];
        }
        self.by_channel.get(&epg_id.to_lowercase()).map_or(&[], Vec::as_slice)
    }

    pub fn channels(&self) -> usize {
        self.by_channel.len()
    }
}

/// Loads the guide from disk if recent (unless `force`), else downloads it.
pub fn fetch(creds: &Creds, force: bool) -> Result<Guide, String> {
    let file = creds.cache_dir().join("xmltv.xml");
    let fresh = std::fs::metadata(&file)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| SystemTime::now().duration_since(t).ok())
        .is_some_and(|age| age < CACHE_MAX_AGE);
    let bytes = match (fresh && !force).then(|| std::fs::read(&file).ok()).flatten() {
        Some(bytes) => bytes,
        None => match download(creds) {
            Ok(bytes) => {
                let _ = std::fs::create_dir_all(file.parent().unwrap());
                let _ = std::fs::write(&file, &bytes);
                bytes
            }
            // Offline: an old guide is better than none.
            Err(e) => std::fs::read(&file).map_err(|_| e)?,
        },
    };
    parse(&bytes, now_secs())
}

fn download(creds: &Creds) -> Result<Vec<u8>, String> {
    let resp = agent().get(&creds.xmltv_url()).call().map_err(|e| format!("TV guide download failed: {e}"))?;
    let mut bytes = Vec::new();
    resp.into_reader().read_to_end(&mut bytes).map_err(|e| format!("TV guide download failed: {e}"))?;
    Ok(bytes)
}

pub fn now_secs() -> i64 {
    SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

fn parse(xml: &[u8], now: i64) -> Result<Guide, String> {
    let mut reader = quick_xml::Reader::from_reader(xml);
    reader.config_mut().trim_text(true);
    let mut by_channel: HashMap<String, Vec<Programme>> = HashMap::new();
    let mut buf = Vec::new();
    // The programme being read: channel, start, stop, start in server time.
    let mut current: Option<(String, i64, i64, String)> = None;
    let (mut title, mut desc) = (String::new(), String::new());
    #[derive(PartialEq)]
    enum In {
        Other,
        Title,
        Desc,
    }
    let mut inside = In::Other;
    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => match e.name().as_ref() {
                b"programme" => {
                    let (mut channel, mut start, mut stop) = (String::new(), String::new(), String::new());
                    for a in e.attributes().flatten() {
                        let v = a.unescape_value().map(|v| v.into_owned()).unwrap_or_default();
                        match a.key.as_ref() {
                            b"channel" => channel = v,
                            b"start" => start = v,
                            b"stop" => stop = v,
                            _ => {}
                        }
                    }
                    current = match (xmltv_time(&start), xmltv_time(&stop)) {
                        (Some(s), Some(t)) if t > now - KEEP_PAST_SECS => {
                            Some((channel.to_lowercase(), s, t, server_time(&start)))
                        }
                        _ => None,
                    };
                    title.clear();
                    desc.clear();
                }
                b"title" if current.is_some() && title.is_empty() => inside = In::Title,
                b"desc" if current.is_some() && desc.is_empty() => inside = In::Desc,
                _ => {}
            },
            Ok(Event::Text(t)) => {
                if inside != In::Other {
                    let text = t.unescape().map(|v| v.into_owned()).unwrap_or_default();
                    match inside {
                        In::Title => title.push_str(&text),
                        In::Desc => desc.push_str(&text),
                        In::Other => {}
                    }
                }
            }
            Ok(Event::CData(t)) => {
                let text = String::from_utf8_lossy(&t).into_owned();
                match inside {
                    In::Title => title.push_str(&text),
                    In::Desc => desc.push_str(&text),
                    In::Other => {}
                }
            }
            Ok(Event::End(e)) => match e.name().as_ref() {
                b"title" | b"desc" => inside = In::Other,
                b"programme" => {
                    if let Some((channel, start, stop, start_server)) = current.take() {
                        by_channel.entry(channel).or_default().push(Programme {
                            start,
                            stop,
                            title: std::mem::take(&mut title),
                            desc: std::mem::take(&mut desc),
                            start_server,
                        });
                    }
                }
                _ => {}
            },
            Ok(Event::Eof) => break,
            Err(e) => {
                if by_channel.is_empty() {
                    return Err(format!("Could not read the TV guide: {e}"));
                }
                break;
            }
            _ => {}
        }
        buf.clear();
    }
    for list in by_channel.values_mut() {
        list.sort_by_key(|p| p.start);
        list.dedup_by_key(|p| p.start);
    }
    Ok(Guide { by_channel })
}

/// "20261118010000 +0100" -> Unix seconds.
fn xmltv_time(s: &str) -> Option<i64> {
    let s = s.trim();
    let digits = s.get(..14)?;
    if !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let n = |a: usize, b: usize| digits[a..b].parse::<i64>().ok();
    let (y, mo, d, h, mi, se) = (n(0, 4)?, n(4, 6)?, n(6, 8)?, n(8, 10)?, n(10, 12)?, n(12, 14)?);
    let mut t = days_from_civil(y, mo, d) * 86400 + h * 3600 + mi * 60 + se;
    let tz = s[14..].trim();
    if tz.len() == 5 && (tz.starts_with('+') || tz.starts_with('-')) {
        let off = tz[1..3].parse::<i64>().ok()? * 3600 + tz[3..5].parse::<i64>().ok()? * 60;
        t -= if tz.starts_with('-') { -off } else { off };
    }
    Some(t)
}

/// "20261118010000 +0100" -> "2026-11-18:01-00".
fn server_time(s: &str) -> String {
    match s.get(..12) {
        Some(d) => format!("{}-{}-{}:{}-{}", &d[0..4], &d[4..6], &d[6..8], &d[8..10], &d[10..12]),
        None => String::new(),
    }
}

/// Days since 1970-01-01 of a proleptic Gregorian date.
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times() {
        assert_eq!(xmltv_time("19700101000000 +0000"), Some(0));
        assert_eq!(xmltv_time("19700101010000 +0100"), Some(0));
        // The server said 2026-11-19 00:36:35 (+0100) was 1795044995.
        assert_eq!(xmltv_time("20261119003635 +0100"), Some(1_795_044_995));
        assert_eq!(server_time("20261118010000 +0100"), "2026-11-18:01-00");
    }

    #[test]
    fn parses_programmes() {
        let xml = br#"<?xml version="1.0"?><tv><channel id="A.ae"><display-name>A</display-name></channel>
            <programme start="20300101100000 +0000" stop="20300101110000 +0000" channel="A.ae"><title>News &amp; more</title><desc>D</desc></programme>
            <programme start="20300101090000 +0000" stop="20300101100000 +0000" channel="A.ae"><title>Early</title></programme></tv>"#;
        let g = parse(xml, 0).unwrap();
        let list = g.programmes("a.AE");
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].title, "Early");
        assert_eq!(list[1].title, "News & more");
    }
}

/// For tests: a guide read from an XMLTV file.
#[cfg(test)]
pub(crate) fn parse_file(path: &std::path::Path) -> Guide {
    parse(&std::fs::read(path).unwrap_or_default(), now_secs()).unwrap_or_default()
}
