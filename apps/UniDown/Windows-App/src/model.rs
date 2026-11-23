//! What a checked link turns into: a post with one or more pieces of media,
//! each with one or more qualities to download.

/// HTTP headers to send when fetching a file or preview.
pub type Headers = Vec<(String, String)>;

#[derive(Clone, Debug)]
pub enum Mode {
    /// Fetch this URL directly.
    Direct { url: String },
    /// Let yt-dlp download the page's media with this format selector.
    YtDlp { selector: String },
}

#[derive(Clone, Debug)]
pub struct Quality {
    pub label: String,
    pub mode: Mode,
    pub headers: Headers,
    pub ext: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Video,
    Image,
}

#[derive(Clone, Debug)]
pub struct Media {
    pub kind: Kind,
    pub qualities: Vec<Quality>,
    pub thumbnail: Option<String>,
    pub thumb_headers: Headers,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub duration: Option<f64>,
    /// The page yt-dlp re-reads when downloading.
    pub page_url: Option<String>,
    /// Position in a yt-dlp playlist (1-based), for multi-video posts.
    pub playlist_index: Option<usize>,
}

impl Media {
    pub fn new(kind: Kind, qualities: Vec<Quality>) -> Self {
        Media {
            kind,
            qualities,
            thumbnail: None,
            thumb_headers: Vec::new(),
            width: None,
            height: None,
            duration: None,
            page_url: None,
            playlist_index: None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Post {
    /// "tiktok", "instagram", …, or "web" for ordinary pages.
    pub platform: String,
    pub title: String,
    pub author: Option<String>,
    pub media: Vec<Media>,
    pub id: String,
}

impl Post {
    pub fn count(&self, kind: Kind) -> usize {
        self.media.iter().filter(|m| m.kind == kind).count()
    }
}
