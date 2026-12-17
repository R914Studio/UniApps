use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub const MAX_TIMESHIFT_MINUTES: u32 = 180;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Channel {
    pub name: String,
    /// Xtream stream id (used when `custom_url` is empty).
    #[serde(default)]
    pub stream_id: String,
    /// Optional full stream URL that overrides the Xtream id.
    #[serde(default)]
    pub custom_url: String,
}

/// Picture settings: one set for everything that plays (live, movies,
/// series). Sliders run from -50 to 50 (0 = unchanged), sharpness 0 to 100.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Picture {
    /// NVIDIA RTX Video Super Resolution, up to the screen's height (max 4K).
    pub ai_upscale: bool,
    /// NVIDIA RTX Video HDR (only shows when HDR is on in Windows).
    pub rtx_hdr: bool,
    /// Deinterlace interlaced streams (others are left alone).
    pub deinterlace: bool,
    /// Smooth out banding in gradients.
    pub deband: bool,
    /// High-quality scaling filters.
    pub hq_scaling: bool,
    /// Match the video to the screen's refresh rate and blend frames.
    pub smooth_motion: bool,
    pub sharpness: f32,
    pub brightness: f32,
    pub contrast: f32,
    pub saturation: f32,
    pub gamma: f32,
}

impl Default for Picture {
    fn default() -> Self {
        Self {
            ai_upscale: true,
            rtx_hdr: false,
            deinterlace: true,
            deband: true,
            hq_scaling: true,
            smooth_motion: false,
            sharpness: 0.0,
            brightness: 0.0,
            contrast: 0.0,
            saturation: 0.0,
            gamma: 0.0,
        }
    }
}

/// Where the picture-in-picture window was last, in physical pixels.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PipPlace {
    /// Windows' name for the screen, e.g. `\\.\DISPLAY2`.
    pub monitor: String,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub server: String,
    pub username: String,
    pub password: String,
    /// "ts" or "m3u8"
    pub stream_format: String,
    pub volume: f32,
    pub muted: bool,
    /// Show the captions (subtitles) a stream carries. Off by default: many
    /// channels send broken closed captions.
    pub captions: bool,
    /// Minutes of the current channel kept on disk for rewinding (0 = off).
    pub timeshift_minutes: u32,
    /// Keep the picture-in-picture window above other windows.
    pub pip_on_top: bool,
    pub pip_place: Option<PipPlace>,
    pub channels: Vec<Channel>,
    /// Live category ids in the order they were dragged into; the others
    /// follow in the provider's order.
    pub live_category_order: Vec<String>,
    /// Widths (points) of the Live tab's categories and side panel; the
    /// channel list takes the rest.
    pub live_categories_width: f32,
    pub live_panel_width: f32,
    pub picture: Picture,
    /// Fixed slots from older versions, moved into `channels` on load.
    #[serde(rename = "slots", skip_serializing)]
    legacy_slots: Vec<Option<Channel>>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            server: String::new(),
            username: String::new(),
            password: String::new(),
            stream_format: "ts".into(),
            volume: 80.0,
            muted: false,
            captions: false,
            timeshift_minutes: MAX_TIMESHIFT_MINUTES,
            pip_on_top: true,
            pip_place: None,
            channels: Vec::new(),
            live_category_order: Vec::new(),
            live_categories_width: crate::ui::live::CATEGORIES_WIDTH,
            live_panel_width: crate::ui::live::PANEL_WIDTH,
            picture: Picture::default(),
            legacy_slots: Vec::new(),
        }
    }
}

impl Config {
    fn path() -> PathBuf {
        let base = std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        base.join("UNITV").join("config.json")
    }

    pub fn load() -> Self {
        let mut cfg: Config = std::fs::read_to_string(Self::path())
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        let legacy = std::mem::take(&mut cfg.legacy_slots);
        if cfg.channels.is_empty() {
            cfg.channels = legacy.into_iter().flatten().collect();
        }
        cfg.timeshift_minutes = cfg.timeshift_minutes.min(MAX_TIMESHIFT_MINUTES);
        if cfg.stream_format != "m3u8" {
            cfg.stream_format = "ts".into();
        }
        cfg
    }

    pub fn save(&self) -> Result<(), String> {
        let path = Self::path();
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(&path, json).map_err(|e| e.to_string())
    }

    pub fn has_credentials(&self) -> bool {
        !self.server.trim().is_empty() && !self.username.trim().is_empty()
    }

    pub fn creds(&self) -> crate::xtream::Creds {
        crate::xtream::Creds::new(&self.server, &self.username, &self.password)
    }

    pub fn stream_url(&self, ch: &Channel) -> String {
        if !ch.custom_url.trim().is_empty() {
            return ch.custom_url.trim().to_string();
        }
        self.creds().live_url(ch.stream_id.trim(), &self.stream_format)
    }
}
