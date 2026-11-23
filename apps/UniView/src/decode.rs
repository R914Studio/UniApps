//! Image decoding (runs on background threads).
//!
//! Every decoded image is turned into a small "mip chain": the full image plus
//! successive half-size copies. The viewer uploads only the level that matches
//! the size on screen, which keeps downscaled photos sharp (no shimmer) and makes
//! switching between big photos fast.

use std::{path::Path, sync::Arc};

use eframe::egui::{Color32, ColorImage};
use image::{DynamicImage, ImageDecoder, ImageReader, imageops::FilterType};

pub struct Decoded {
    /// levels[0] is the full-resolution image (possibly reduced to the GPU's
    /// max texture size); each next level is half the size of the previous one.
    pub levels: Vec<Arc<ColorImage>>,
    /// Pixel size of the original image (after EXIF orientation).
    pub orig_size: [u32; 2],
    pub has_alpha: bool,
    pub format: String,
    pub file_size: u64,
}

/// Smallest mip level we bother creating.
const MIN_LEVEL_SIDE: usize = 256;

pub fn decode(path: &Path, max_side: u32) -> Result<Decoded, String> {
    let file_size = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    let mut decoded = if ext == "svg" || ext == "svgz" {
        decode_svg(path, max_side)?
    } else {
        decode_raster(path, max_side)?
    };
    decoded.file_size = file_size;
    Ok(decoded)
}

fn decode_raster(path: &Path, max_side: u32) -> Result<Decoded, String> {
    let mut reader = ImageReader::open(path)
        .map_err(|e| e.to_string())?
        .with_guessed_format()
        .map_err(|e| e.to_string())?;
    reader.no_limits();
    let format = reader
        .format()
        .map(|f| f.extensions_str().first().copied().unwrap_or("?").to_ascii_uppercase())
        .unwrap_or_else(|| "?".into());

    let mut decoder = reader.into_decoder().map_err(|e| e.to_string())?;
    let orientation = decoder.orientation().unwrap_or(image::metadata::Orientation::NoTransforms);
    let mut img = DynamicImage::from_decoder(decoder).map_err(|e| e.to_string())?;
    img.apply_orientation(orientation);

    let has_alpha = img.color().has_alpha();
    let orig_size = [img.width(), img.height()];
    if img.width() > max_side || img.height() > max_side {
        img = img.resize(max_side, max_side, FilterType::Triangle);
    }
    let rgba = img.into_rgba8();
    let base = ColorImage::from_rgba_unmultiplied(
        [rgba.width() as usize, rgba.height() as usize],
        rgba.as_raw(),
    );
    Ok(Decoded { levels: build_levels(base), orig_size, has_alpha, format, file_size: 0 })
}

fn decode_svg(path: &Path, max_side: u32) -> Result<Decoded, String> {
    use resvg::{tiny_skia, usvg};
    let data = std::fs::read(path).map_err(|e| e.to_string())?;
    // Built without raster-image/text features and with no resource dir:
    // an SVG can never pull in external files or URLs.
    let tree = usvg::Tree::from_data(&data, &usvg::Options::default()).map_err(|e| e.to_string())?;
    let size = tree.size();
    let longest = size.width().max(size.height()).max(1.0);
    // Render at least 2048 px on the long side so zooming in stays crisp.
    let scale = (2048.0 / longest).max(1.0).min(max_side as f32 / longest);
    let w = ((size.width() * scale).round() as u32).max(1);
    let h = ((size.height() * scale).round() as u32).max(1);
    let mut pixmap = tiny_skia::Pixmap::new(w, h).ok_or("SVG is too large")?;
    resvg::render(&tree, tiny_skia::Transform::from_scale(scale, scale), &mut pixmap.as_mut());
    let base = ColorImage::from_rgba_premultiplied([w as usize, h as usize], pixmap.data());
    Ok(Decoded {
        levels: build_levels(base),
        orig_size: [size.width().round().max(1.0) as u32, size.height().round().max(1.0) as u32],
        has_alpha: true,
        format: "SVG".into(),
        file_size: 0,
    })
}

fn build_levels(base: ColorImage) -> Vec<Arc<ColorImage>> {
    let mut levels = vec![Arc::new(base)];
    loop {
        let last = levels.last().unwrap();
        if last.size[0].max(last.size[1]) / 2 < MIN_LEVEL_SIDE {
            break;
        }
        let next = half(last);
        levels.push(Arc::new(next));
    }
    levels
}

/// 2×2 box downsample. egui colors are premultiplied, so plain averaging is correct.
fn half(img: &ColorImage) -> ColorImage {
    let [w, h] = img.size;
    let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
    let px = &img.pixels;
    let mut out = Vec::with_capacity(nw * nh);
    for y in 0..nh {
        let r0 = (2 * y).min(h - 1) * w;
        let r1 = (2 * y + 1).min(h - 1) * w;
        for x in 0..nw {
            let x0 = (2 * x).min(w - 1);
            let x1 = (2 * x + 1).min(w - 1);
            let quad = [px[r0 + x0], px[r0 + x1], px[r1 + x0], px[r1 + x1]];
            let avg = |f: fn(&Color32) -> u8| {
                ((quad.iter().map(|c| f(c) as u32).sum::<u32>() + 2) / 4) as u8
            };
            out.push(Color32::from_rgba_premultiplied(
                avg(|c| c.r()),
                avg(|c| c.g()),
                avg(|c| c.b()),
                avg(|c| c.a()),
            ));
        }
    }
    ColorImage::new([nw, nh], out)
}
