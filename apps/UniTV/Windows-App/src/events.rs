//! Live events: the TV guide's sports matches and other live sport in the
//! next few days, found once when the app opens (and again for a new
//! account). The same event on several channels is one entry.

use crate::epg::Guide;
use crate::xtream::Catalog;
use std::collections::HashMap;

/// How far ahead events are listed.
pub const WINDOW_SECS: i64 = 72 * 3600;
/// Events listed at most.
const MAX_EVENTS: usize = 2000;

/// The kind of event, for the filter chips and the label on each row.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Kind {
    Football,
    Basketball,
    Tennis,
    Motorsport,
    Fighting,
    Cricket,
    Golf,
    OtherSport,
}

impl Kind {
    pub const ALL: [Kind; 8] =
        [Kind::Football, Kind::Basketball, Kind::Tennis, Kind::Motorsport, Kind::Fighting, Kind::Cricket, Kind::Golf, Kind::OtherSport];

    pub fn label(self) -> &'static str {
        match self {
            Kind::Football => "Football",
            Kind::Basketball => "Basketball",
            Kind::Tennis => "Tennis",
            Kind::Motorsport => "Motorsport",
            Kind::Fighting => "Fighting",
            Kind::Cricket => "Cricket",
            Kind::Golf => "Golf",
            Kind::OtherSport => "Sport",
        }
    }
}

#[derive(Clone, Debug)]
pub struct LiveEvent {
    /// Unix seconds.
    pub start: i64,
    pub stop: i64,
    pub title: String,
    pub desc: String,
    pub kind: Kind,
    /// Ids of the channels showing it (sports channels first).
    pub channels: Vec<String>,
}

// Words are matched in the lowercased title and description.
const FOOTBALL: &[&str] = &[
    "football", "soccer", "premier league", "la liga", "laliga", "serie a", "bundesliga", "ligue 1", "champions league", "europa league",
    "conference league", "uefa", "fifa", "world cup", "copa", "eredivisie", "mls", "saudi pro", "roshn", "afc", "caf", "fa cup",
    "carabao", "efl", "super cup", "supercopa", "كرة القدم", "الدوري", "دوري", "كأس", "كاس", "مباراة", "روشن",
];
const BASKETBALL: &[&str] = &["basketball", "nba", "euroleague", "wnba", "ncaa basketball", "كرة السلة", "السلة"];
const TENNIS: &[&str] = &["tennis", "atp", "wta", "wimbledon", "roland garros", "us open", "australian open", "davis cup", "التنس", "تنس"];
const MOTORSPORT: &[&str] = &[
    "formula 1", "formula one", "f1 ", "grand prix", "motogp", "nascar", "indycar", "rally", "formula e", "superbike", "الفورمولا", "فورمولا", "سباق",
];
const FIGHTING: &[&str] = &["ufc", "boxing", "wwe", "mma", "bellator", "pfl", "fight night", "ملاكمة", "المصارعة", "مصارعة"];
const CRICKET: &[&str] = &["cricket", "ipl", "t20", "odi", "test match", "the ashes", "كريكيت"];
const GOLF: &[&str] = &["golf", "pga", "lpga", "liv golf", "ryder cup", "الجولف", "غولف"];
/// Checked before the others: show jumping has "Grand Prix" and "Champions" too.
const EQUESTRIAN: &[&str] = &["show jumping", "jumping", "equestrian", "longines", "dressage", "فروسية"];
const OTHER_SPORT: &[&str] = &[
    "sport", "rugby", "nfl", "nhl", "mlb", "volleyball", "handball", "hockey", "baseball", "cycling", "tour de france", "athletics",
    "olympic", "darts", "snooker", "horse racing", "padel", "esports", "رياضة", "رياضي", "كرة اليد", "الطائرة", "هوكي", "ألعاب القوى", "فروسية",
];
/// Marks a programme as shown live.
const LIVE_MARKS: &[&str] = &["live", "en vivo", "en direct", "مباشر", "بث حي", "بث مباشر"];
/// Marks a programme that isn't a live event: replays, highlights, magazines,
/// studio shows and channel promotions.
const NOT_LIVE: &[&str] = &[
    "replay", "highlights", "repeat", "re-run", "rerun", "(r)", "classic", "classics", "best of", "magazine", "review", "preview",
    "show", "stories", "years", "weekly", "daily", "segment", "news", "coverage", "network", "countdown", "build-up", "pre-match",
    "post-match", "analysis", "debate", "talk", "story", "documentary", "film", "movie", "rewind", "retro", "throwback", "flashback",
    "special", "today", "tonight", "report", "extra time", "à bientôt", "bientôt", "programme", "program", "encore", "desk",
    "chaîne", "journal", "timeshift", "studio", "lounge", "club", "insider", "legends", "inside", "podcast", "radio", "archive",
    "good morning", "morning", "breakfast", "first take", "hot stove", "kickoff show", "tonight show", "مختارات", "إعادة", "اعادة",
    "ملخص", "أهداف", "اهداف", "مسجل", "استوديو", "ستوديو", "برنامج", "تحليل", "أستوديو", "نشرة", "وثائقي",
];
/// In a title, marks a sports programme as the event itself.
const EVENT_WORDS: &[&str] = &[
    "grand prix", "race", "qualifying", "practice", "sprint", "final", "finals", "semi-final", "semi final", "quarter-final",
    "quarter final", "round", "stage", "fight night", "championship", "championships", "open", "cup", "tour", "rally", "derby",
    "game", "match", "play offs", "playoffs", "play-off", "play-offs", "matchday", "md", "week", "gameweek", "tournament", "masters",
    "مباراة", "نهائي", "الجولة", "بطولة", "كأس",
];
/// Channel names and categories that are sports channels.
const SPORTS_CHANNEL: &[&str] = &[
    "sport", "sports", "sp⚽rts", "ssc", "alkass", "al kass", "al-kass", "thamanya", "ثمانية", "espn", "dazn", "sky sports",
    "tnt sports", "eurosport", "euro sport", "arena", "setanta", "supersport", "fox sports", "nba tv", "nfl", "mlb", "nhl", "golf",
    "racing", "رياض", "الكأس", "ad sports", "canal+ foot", "rmc sport", "l'equipe", "willow",
];

/// Whether `word` is in `text`: English words whole (so "odi" isn't found in
/// "periodic"), other scripts anywhere (Arabic joins "ال" and other letters on).
fn has_word(text: &str, word: &str) -> bool {
    if !word.is_ascii() {
        return text.contains(word);
    }
    let edge = |c: Option<char>| c.is_none_or(|c| !c.is_alphanumeric());
    let mut from = 0;
    while let Some(i) = text[from..].find(word) {
        let at = from + i;
        let end = at + word.len();
        if edge(text[..at].chars().next_back()) && edge(text[end..].chars().next()) {
            return true;
        }
        from = at + word.len().max(1);
        while !text.is_char_boundary(from) {
            from += 1;
        }
    }
    false
}

fn has(text: &str, words: &[&str]) -> bool {
    words.iter().any(|w| has_word(text, w.trim()))
}

/// "Team A v Team B", "A vs B", "A × B", "A - B" (with names either side).
fn looks_like_match(title: &str) -> bool {
    let t = format!(" {title} ");
    if [" v ", " vs ", " vs. ", " × ", " x ", " ضد "].iter().any(|m| t.contains(m)) {
        return true;
    }
    // "Al Hilal - Al Nassr": a dash with words on both sides, not "Show - Episode 3".
    if let Some((a, b)) = title.split_once(" - ") {
        let words = |s: &str| s.split_whitespace().filter(|w| w.chars().any(char::is_alphabetic)).count();
        return (1..=4).contains(&words(a)) && (1..=4).contains(&words(b)) && !b.chars().any(|c| c.is_ascii_digit());
    }
    false
}

fn sport_kind(text: &str) -> Option<Kind> {
    for (kind, words) in [
        (Kind::OtherSport, EQUESTRIAN),
        (Kind::Fighting, FIGHTING),
        (Kind::Football, FOOTBALL),
        (Kind::Basketball, BASKETBALL),
        (Kind::Tennis, TENNIS),
        (Kind::Motorsport, MOTORSPORT),
        (Kind::Cricket, CRICKET),
        (Kind::Golf, GOLF),
        (Kind::OtherSport, OTHER_SPORT),
    ] {
        if has(text, words) {
            return Some(kind);
        }
    }
    None
}

/// Whether a programme is a live sports event, and what kind. It must be
/// sport (by its words, or by its channel) and look like the event itself:
/// a match ("A v B"), marked live, an event word ("Grand Prix", "Final"…),
/// or a short title on a sports channel ("NBA Basketball", "LaLiga").
pub fn classify(title: &str, desc: &str, sports_channel: bool) -> Option<Kind> {
    let t = title.to_lowercase();
    if has(&t, NOT_LIVE) {
        return None;
    }
    // "Lakers at Celtics" is a match on a sports channel.
    let is_match = looks_like_match(&t) || (sports_channel && (t.contains(" at ") || t.contains(" @ ")));
    let live = has(&t, LIVE_MARKS);
    let words = t.split_whitespace().filter(|w| w.chars().any(char::is_alphanumeric)).count();
    let in_title = sport_kind(&t);
    // A short title on a sports channel counts when it names a sport ("NBA Basketball").
    let event = is_match || live || has(&t, EVENT_WORDS) || (sports_channel && words <= 3 && in_title.is_some());
    if !event {
        return None;
    }
    // The sport from the title first; for a match or on a sports channel the
    // description may say which one.
    match in_title {
        Some(kind) => Some(kind),
        None if is_match || sports_channel => match sport_kind(&desc.to_lowercase()) {
            Some(kind) => Some(kind),
            None if sports_channel && (is_match || live) => Some(Kind::OtherSport),
            None => None,
        },
        None => None,
    }
}

/// The same event on several channels: the title without live marks,
/// punctuation and spacing.
fn event_key(title: &str, start: i64) -> (String, i64) {
    let mut t = title.to_lowercase();
    for w in LIVE_MARKS {
        t = t.replace(w, " ");
    }
    t = t.replace(" vs. ", " v ").replace(" vs ", " v ");
    let t: String = t.chars().filter(|c| c.is_alphanumeric() || c.is_whitespace()).collect();
    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    (t, start / 900) // within the same quarter hour
}

/// Live events in the guide from `now` to `now + WINDOW_SECS`, soonest first.
pub fn find(cat: &Catalog, guide: &Guide, now: i64) -> Vec<LiveEvent> {
    let until = now + WINDOW_SECS;
    let mut events: Vec<LiveEvent> = Vec::new();
    let mut index: HashMap<(String, i64), usize> = HashMap::new();
    for s in &cat.live {
        if s.epg_id.is_empty() {
            continue;
        }
        let progs = guide.programmes(&s.epg_id);
        if progs.is_empty() {
            continue;
        }
        let category = cat.live_category(&s.category_id).to_lowercase();
        let sports = has(&s.name_lc, SPORTS_CHANNEL) || has(&category, SPORTS_CHANNEL);
        for p in progs.iter().filter(|p| p.stop > now && p.start < until) {
            let Some(kind) = classify(&p.title, &p.desc, sports) else { continue };
            let key = event_key(&p.title, p.start);
            match index.get(&key) {
                Some(&i) => {
                    let e = &mut events[i];
                    if !e.channels.contains(&s.id) {
                        // Sports channels go first.
                        if sports {
                            e.channels.insert(0, s.id.clone());
                        } else {
                            e.channels.push(s.id.clone());
                        }
                    }
                    if e.desc.is_empty() {
                        e.desc = p.desc.clone();
                    }
                }
                None => {
                    index.insert(key, events.len());
                    events.push(LiveEvent {
                        start: p.start,
                        stop: p.stop,
                        title: p.title.clone(),
                        desc: p.desc.clone(),
                        kind,
                        channels: vec![s.id.clone()],
                    });
                }
            }
        }
    }
    events.sort_by(|a, b| a.start.cmp(&b.start).then_with(|| b.channels.len().cmp(&a.channels.len())));
    events.truncate(MAX_EVENTS);
    events
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_and_sport_are_events() {
        // A match whose sport isn't named counts only on a sports channel.
        assert_eq!(classify("Al Hilal v Al Nassr", "", false), None);
        assert_eq!(classify("Al Hilal v Al Nassr", "", true), Some(Kind::OtherSport));
        assert_eq!(classify("Al Hilal v Al Nassr", "Saudi Pro League", false), Some(Kind::Football));
        assert_eq!(classify("Real Madrid vs Barcelona", "La Liga", true), Some(Kind::Football));
        assert_eq!(classify("NBA: Lakers at Celtics", "", true), Some(Kind::Basketball));
        assert_eq!(classify("الهلال - النصر", "الدوري السعودي", true), Some(Kind::Football));
        assert_eq!(classify("LIVE: UFC Fight Night", "", false), Some(Kind::Fighting));
        assert_eq!(classify("F1 Qatar Grand Prix - 2026 -Main Race", "", true), Some(Kind::Motorsport));
        assert_eq!(classify("NBA Basketball", "", true), Some(Kind::Basketball));
        assert_eq!(classify("College Football", "", true), Some(Kind::Football));
    }

    #[test]
    fn replays_and_ordinary_shows_are_not() {
        assert_eq!(classify("Al Hilal v Al Nassr (Replay)", "Saudi Pro League", true), None);
        assert_eq!(classify("Premier League Highlights", "", true), None);
        assert_eq!(classify("ملخص مباراة الهلال والنصر", "", true), None);
        assert_eq!(classify("Evening News", "", false), None);
        assert_eq!(classify("True Crime Files - Episode 3", "", false), None);
        assert_eq!(classify("A film about football", "Drama", false), None);
        // Live news and films aren't sport.
        assert_eq!(classify("Live: America's Newsroom", "", false), None);
        assert_eq!(classify("Live Free or Die Hard", "", false), None);
        assert_eq!(classify("Live: Concert from Cairo", "", false), None);
        // Magazines and promotions on sports channels.
        assert_eq!(classify("EPL Stories 2026/2027 EP.20", "", true), None);
        assert_eq!(classify("The UCL Show", "", true), None);
        assert_eq!(classify("Premier League Years", "", true), None);
        assert_eq!(classify("beIN SPORTS XTRA For Live And Exclusive Coverage of Premium Sporting Events", "", true), None);
        assert_eq!(classify("A bientôt sur Eurosport 360", "", true), None);
        assert_eq!(classify("Live: First Take", "", true), None);
        assert_eq!(classify("Good Morning Football", "", true), None);
        assert_eq!(classify("Fire Masters", "", false), None);
    }

    #[test]
    fn whole_words() {
        assert!(has_word("odi series", "odi"));
        assert!(!has_word("periodic table", "odi"));
        assert!(has_word("الدوري السعودي", "دوري"));
    }

    #[test]
    fn same_event_same_key() {
        assert_eq!(event_key("LIVE: Al Hilal v Al Nassr", 3600), event_key("Al Hilal v Al Nassr", 3700));
        assert_ne!(event_key("Al Hilal v Al Nassr", 3600), event_key("Al Hilal v Al Nassr", 3600 + 86400));
    }

    /// Runs on the guide and lists cached on this PC (cargo test real_guide -- --ignored --nocapture).
    #[test]
    #[ignore]
    fn real_guide() {
        let root = crate::xtream::cache_root();
        let Some(dir) = std::fs::read_dir(&root).ok().and_then(|d| d.flatten().map(|e| e.path()).find(|p| p.join("xmltv.xml").is_file())) else {
            return;
        };
        let t0 = std::time::Instant::now();
        let cat = crate::xtream::live_from_cache(&dir);
        let guide = crate::epg::parse_file(&dir.join("xmltv.xml"));
        let t1 = std::time::Instant::now();
        let events = find(&cat, &guide, crate::epg::now_secs());
        let t2 = std::time::Instant::now();
        println!("channels {}, guide channels {}, load {:?}, find {:?}, events {}", cat.live.len(), guide.channels(), t1 - t0, t2 - t1, events.len());
        let mut by_kind: HashMap<Kind, usize> = HashMap::new();
        for e in &events {
            *by_kind.entry(e.kind).or_default() += 1;
        }
        println!("{by_kind:?}");
        if let (Some(f), Some(l)) = (events.first(), events.last()) {
            println!("first {} {}  last {} {}", crate::ui::day_label(f.start), crate::ui::clock(f.start), crate::ui::day_label(l.start), crate::ui::clock(l.start));
        }
        for e in events.iter().take(25) {
            let names: Vec<&str> = e.channels.iter().take(3).filter_map(|id| cat.live(id)).map(|s| s.name.as_str()).collect();
            println!("{} {:>10} | {} | {} ch: {}", crate::ui::clock(e.start), e.kind.label(), e.title, e.channels.len(), names.join(", "));
        }
    }
}
