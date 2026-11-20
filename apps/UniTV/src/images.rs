//! Channel logos, posters and backdrops: downloaded once to a disk cache,
//! scaled down, and kept as textures while they are being shown.

use crate::loader::Loader;
use crate::xtream::{agent, cache_root, fnv64};
use eframe::egui::{self, ColorImage, TextureHandle, TextureOptions};
use std::collections::HashMap;
use std::io::Read;
use std::path::PathBuf;
use std::time::Duration;

/// Textures beyond this many are dropped, least recently shown first.
const MAX_TEXTURES: usize = 260;
const MAX_DOWNLOAD_BYTES: u64 = 8 * 1024 * 1024;

/// How big an image is kept (longest side in pixels).
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Size {
    /// Channel logos.
    Logo = 160,
    /// Posters and episode stills.
    Poster = 420,
    /// Wide backdrops in the movie and series headers.
    Backdrop = 1100,
}

#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Key {
    url: String,
    size: Size,
}

pub struct Images {
    loader: Loader<Key, ColorImage>,
    textures: HashMap<Key, (TextureHandle, u64)>,
    frame: u64,
}

impl Images {
    pub fn new(ctx: &egui::Context) -> Self {
        Self { loader: Loader::new(ctx, 8, 400, |k: &Key| load(&k.url, k.size)), textures: HashMap::new(), frame: 0 }
    }

    /// Call once per frame: turns finished downloads into textures and drops
    /// textures that haven't been shown for a while.
    pub fn begin_frame(&mut self, ctx: &egui::Context) {
        self.frame += 1;
        for key in self.loader.poll() {
            if let Some(image) = self.loader.take(&key) {
                let tex = ctx.load_texture(key.url.clone(), image, TextureOptions::LINEAR);
                self.textures.insert(key, (tex, self.frame));
            }
        }
        if self.textures.len() > MAX_TEXTURES {
            let mut ages: Vec<u64> = self.textures.values().map(|(_, f)| *f).collect();
            ages.sort_unstable();
            let cutoff = ages[self.textures.len() - MAX_TEXTURES * 3 / 4];
            let frame = self.frame;
            self.textures.retain(|_, (_, f)| *f >= cutoff || *f + 2 >= frame);
        }
    }

    /// The texture for `url` if it has loaded; starts loading it otherwise.
    pub fn get(&mut self, url: &str, size: Size) -> Option<TextureHandle> {
        if url.is_empty() || !(url.starts_with("http://") || url.starts_with("https://")) {
            return None;
        }
        let key = Key { url: url.to_string(), size };
        if let Some((tex, used)) = self.textures.get_mut(&key) {
            *used = self.frame;
            return Some(tex.clone());
        }
        // Finished images are moved into `textures` by `begin_frame`.
        self.loader.request(&key);
        None
    }
}

fn disk_path(url: &str) -> PathBuf {
    cache_root().join("images").join(format!("{:016x}", fnv64(url)))
}

fn load(url: &str, size: Size) -> Result<ColorImage, String> {
    let path = disk_path(url);
    let bytes = match std::fs::read(&path) {
        Ok(b) if !b.is_empty() => b,
        _ => {
            let resp = agent()
                .get(url)
                .timeout(Duration::from_secs(20))
                .call()
                .map_err(|e| e.to_string())?;
            let mut bytes = Vec::new();
            resp.into_reader().take(MAX_DOWNLOAD_BYTES).read_to_end(&mut bytes).map_err(|e| e.to_string())?;
            let _ = std::fs::create_dir_all(path.parent().unwrap());
            let _ = std::fs::write(&path, &bytes);
            bytes
        }
    };
    let img = image::load_from_memory(&bytes).map_err(|e| e.to_string())?;
    let max = size as u32;
    let img = if img.width() > max || img.height() > max {
        img.resize(max, max, image::imageops::FilterType::Triangle)
    } else {
        img
    };
    let rgba = img.to_rgba8();
    Ok(ColorImage::from_rgba_unmultiplied([rgba.width() as usize, rgba.height() as usize], rgba.as_raw()))
}
