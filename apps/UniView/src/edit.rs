//! Photo edits: what can be changed, and applying it to pixels. The same
//! code makes the on-screen preview (from a smaller copy) and the saved file
//! (from the full-size original).

use std::path::Path;

use image::{DynamicImage, ImageDecoder, ImageEncoder, ImageReader, RgbaImage, imageops};
use rayon::prelude::*;

/// A tone curve: points (x, y) in 0..=1, sorted by x, from x = 0 to x = 1.
#[derive(Clone, PartialEq, Debug)]
pub struct Curve(pub Vec<[f32; 2]>);

impl Default for Curve {
    fn default() -> Self {
        Curve(vec![[0.0, 0.0], [1.0, 1.0]])
    }
}

impl Curve {
    pub fn is_identity(&self) -> bool {
        self.0.iter().all(|p| (p[0] - p[1]).abs() < 1e-4)
    }

    /// The curve sampled at 256 even steps (smooth, never overshooting:
    /// monotone cubic interpolation).
    pub fn table(&self) -> [f32; 256] {
        let pts = &self.0;
        let mut out = [0.0; 256];
        if pts.len() < 2 {
            for (i, v) in out.iter_mut().enumerate() {
                *v = i as f32 / 255.0;
            }
            return out;
        }
        let n = pts.len();
        let d: Vec<f32> = (0..n - 1).map(|i| (pts[i + 1][1] - pts[i][1]) / (pts[i + 1][0] - pts[i][0]).max(1e-6)).collect();
        let mut m = vec![0.0; n];
        m[0] = d[0];
        m[n - 1] = d[n - 2];
        for i in 1..n - 1 {
            m[i] = if d[i - 1] * d[i] <= 0.0 { 0.0 } else { (d[i - 1] + d[i]) / 2.0 };
        }
        for i in 0..n - 1 {
            if d[i].abs() < 1e-6 {
                m[i] = 0.0;
                m[i + 1] = 0.0;
            } else {
                let (a, b) = (m[i] / d[i], m[i + 1] / d[i]);
                let s = a * a + b * b;
                if s > 9.0 {
                    let t = 3.0 / s.sqrt();
                    m[i] = t * a * d[i];
                    m[i + 1] = t * b * d[i];
                }
            }
        }
        for (k, v) in out.iter_mut().enumerate() {
            let x = k as f32 / 255.0;
            let i = (0..n - 1).find(|&i| x <= pts[i + 1][0]).unwrap_or(n - 2);
            let (x0, x1) = (pts[i][0], pts[i + 1][0]);
            let h = (x1 - x0).max(1e-6);
            let t = ((x - x0) / h).clamp(0.0, 1.0);
            let (t2, t3) = (t * t, t * t * t);
            let y = (2.0 * t3 - 3.0 * t2 + 1.0) * pts[i][1]
                + (t3 - 2.0 * t2 + t) * h * m[i]
                + (-2.0 * t3 + 3.0 * t2) * pts[i + 1][1]
                + (t3 - t2) * h * m[i + 1];
            *v = y.clamp(0.0, 1.0);
        }
        out
    }
}

/// Everything that can be changed. Sliders run from -100 to 100 (0 = no
/// change); sharpness from 0 to 100.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Edits {
    /// Quarter turns clockwise.
    pub quarter_turns: u8,
    pub flip_h: bool,
    pub flip_v: bool,
    /// Degrees, -45..=45 (the picture is enlarged so no corners show).
    pub straighten: f32,
    /// Left, top, right, bottom as fractions of the turned, straightened image.
    pub crop: Option<[f32; 4]>,
    pub exposure: f32,
    pub brightness: f32,
    pub contrast: f32,
    pub highlights: f32,
    pub shadows: f32,
    pub whites: f32,
    pub blacks: f32,
    pub temperature: f32,
    pub tint: f32,
    pub vibrance: f32,
    pub saturation: f32,
    pub sharpness: f32,
    pub clarity: f32,
    pub vignette: f32,
    /// RGB, red, green, blue.
    pub curves: [Curve; 4],
}

impl Edits {
    pub fn is_identity(&self) -> bool {
        *self == Edits::default()
    }
}

/// Applies `e` to `src`. Without `crop`, the crop is left out (for drawing
/// the crop frame over the whole picture).
pub fn render(src: &RgbaImage, e: &Edits, crop: bool) -> RgbaImage {
    let mut img = match e.quarter_turns % 4 {
        1 => imageops::rotate90(src),
        2 => imageops::rotate180(src),
        3 => imageops::rotate270(src),
        _ => src.clone(),
    };
    if e.flip_h {
        imageops::flip_horizontal_in_place(&mut img);
    }
    if e.flip_v {
        imageops::flip_vertical_in_place(&mut img);
    }
    if e.straighten.abs() > 0.01 {
        img = straighten(&img, e.straighten);
    }
    if crop && let Some([l, t, r, b]) = e.crop {
        let (w, h) = (img.width() as f32, img.height() as f32);
        let x = (l * w).round().clamp(0.0, w - 1.0) as u32;
        let y = (t * h).round().clamp(0.0, h - 1.0) as u32;
        let cw = ((r - l) * w).round().max(1.0).min(w - x as f32) as u32;
        let ch = ((b - t) * h).round().max(1.0).min(h - y as f32) as u32;
        img = imageops::crop_imm(&img, x, y, cw, ch).to_image();
    }
    adjust(&mut img, e);
    img
}

/// Rotates by `degrees` (clockwise), enlarged just enough that the corners
/// stay filled. Same size out as in.
fn straighten(img: &RgbaImage, degrees: f32) -> RgbaImage {
    let (w, h) = (img.width() as f32, img.height() as f32);
    let th = degrees.to_radians();
    let (c, s) = (th.cos(), th.sin());
    let zoom = (c + (h / w) * s.abs()).max(c + (w / h) * s.abs());
    let mut out = RgbaImage::new(img.width(), img.height());
    let width = img.width() as usize;
    out.par_chunks_mut(width * 4).enumerate().for_each(|(y, row)| {
        for x in 0..width {
            let dx = (x as f32 + 0.5 - w / 2.0) / zoom;
            let dy = (y as f32 + 0.5 - h / 2.0) / zoom;
            let sx = dx * c + dy * s + w / 2.0 - 0.5;
            let sy = -dx * s + dy * c + h / 2.0 - 0.5;
            let px = bilinear(img, sx, sy);
            row[x * 4..x * 4 + 4].copy_from_slice(&px);
        }
    });
    out
}

fn bilinear(img: &RgbaImage, x: f32, y: f32) -> [u8; 4] {
    let (w, h) = (img.width() as i32, img.height() as i32);
    let (x0, y0) = (x.floor(), y.floor());
    let (fx, fy) = (x - x0, y - y0);
    let at = |xi: i32, yi: i32| img.get_pixel(xi.clamp(0, w - 1) as u32, yi.clamp(0, h - 1) as u32).0;
    let (x0, y0) = (x0 as i32, y0 as i32);
    let (a, b, c, d) = (at(x0, y0), at(x0 + 1, y0), at(x0, y0 + 1), at(x0 + 1, y0 + 1));
    let mut out = [0u8; 4];
    for k in 0..4 {
        let top = a[k] as f32 * (1.0 - fx) + b[k] as f32 * fx;
        let bottom = c[k] as f32 * (1.0 - fx) + d[k] as f32 * fx;
        out[k] = (top * (1.0 - fy) + bottom * fy).round() as u8;
    }
    out
}

fn srgb_to_linear(x: f32) -> f32 {
    if x <= 0.04045 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) }
}

fn linear_to_srgb(x: f32) -> f32 {
    if x <= 0.0031308 { x * 12.92 } else { 1.055 * x.powf(1.0 / 2.4) - 0.055 }
}

/// Light settings (everything but white balance and curves) on one value.
fn tone(mut x: f32, e: &Edits) -> f32 {
    // Black and white points.
    let bp = -e.blacks / 100.0 * 0.12;
    let wp = 1.0 - e.whites / 100.0 * 0.12;
    x = ((x - bp) / (wp - bp)).clamp(0.0, 1.0);
    // Shadows lift / deepen the darker third, highlights the brighter third.
    x += 0.3 * e.shadows / 100.0 * x * (1.0 - x) * (1.0 - x) * 6.75;
    x += 0.3 * e.highlights / 100.0 * x * x * (1.0 - x) * 6.75;
    x = x.clamp(0.0, 1.0);
    // Brightness: midtones up or down, black and white stay put.
    if e.brightness != 0.0 {
        x = x.powf(2f32.powf(-e.brightness / 100.0 * 0.9));
    }
    // Contrast: an S curve around the middle (or flatter, below 0).
    let k = e.contrast / 100.0;
    if k > 0.0 {
        let a = 1.0 + 9.0 * k;
        let sig = |v: f32| 1.0 / (1.0 + (-a * (v - 0.5)).exp());
        let (lo, hi) = (sig(0.0), sig(1.0));
        x = (sig(x) - lo) / (hi - lo);
    } else if k < 0.0 {
        x = 0.5 + (x - 0.5) * (1.0 + 0.6 * k);
    }
    x.clamp(0.0, 1.0)
}

/// One table per channel for white balance, light and curves.
fn tone_tables(e: &Edits) -> [[u8; 256]; 3] {
    let t = e.temperature / 100.0;
    let u = e.tint / 100.0;
    let gains = [1.0 + 0.22 * t + 0.05 * u, 1.0 - 0.18 * u, 1.0 - 0.22 * t + 0.05 * u];
    let ev = 2f32.powf(e.exposure / 100.0 * 2.0);
    let master = e.curves[0].table();
    let lookup = |table: &[f32; 256], x: f32| {
        let f = x.clamp(0.0, 1.0) * 255.0;
        let i = (f as usize).min(254);
        let fr = f - i as f32;
        table[i] * (1.0 - fr) + table[i + 1] * fr
    };
    let mut out = [[0u8; 256]; 3];
    for c in 0..3 {
        let own = e.curves[c + 1].table();
        for v in 0..256 {
            let mut x = v as f32 / 255.0;
            if gains[c] != 1.0 || ev != 1.0 {
                x = linear_to_srgb((srgb_to_linear(x) * gains[c] * ev).min(1.0));
            }
            x = tone(x, e);
            x = lookup(&master, x);
            x = lookup(&own, x);
            out[c][v] = (x * 255.0).round().clamp(0.0, 255.0) as u8;
        }
    }
    out
}

fn adjust(img: &mut RgbaImage, e: &Edits) {
    let (w, h) = (img.width() as usize, img.height() as usize);
    if w == 0 || h == 0 {
        return;
    }
    let tables = tone_tables(e);
    let sat = 1.0 + e.saturation / 100.0;
    let vib = e.vibrance / 100.0;
    img.par_chunks_mut(w * 4).for_each(|row| {
        for px in row.chunks_exact_mut(4) {
            let mut c = [tables[0][px[0] as usize] as f32, tables[1][px[1] as usize] as f32, tables[2][px[2] as usize] as f32];
            if sat != 1.0 || vib != 0.0 {
                let l = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
                let mx = c[0].max(c[1]).max(c[2]);
                let mn = c[0].min(c[1]).min(c[2]);
                let cur = if mx > 0.0 { (mx - mn) / mx } else { 0.0 };
                // Vibrance boosts the dull colours most and spares the vivid ones.
                let amt = sat * (1.0 + vib * (1.0 - cur));
                for v in &mut c {
                    *v = l + (*v - l) * amt;
                }
            }
            for k in 0..3 {
                px[k] = c[k].round().clamp(0.0, 255.0) as u8;
            }
        }
    });

    // Detail works on brightness only, so colours don't fringe.
    let long = w.max(h) as f32;
    if e.clarity != 0.0 || e.sharpness > 0.0 {
        let luma: Vec<f32> = img.pixels().map(|p| 0.2126 * p[0] as f32 + 0.7152 * p[1] as f32 + 0.0722 * p[2] as f32).collect();
        let mut add = vec![0.0f32; w * h];
        if e.clarity != 0.0 {
            let blurred = box_blur(&luma, w, h, ((long / 70.0) as usize).max(2));
            let k = e.clarity / 100.0 * 1.2;
            add.par_iter_mut().enumerate().for_each(|(i, a)| {
                let l = luma[i] / 255.0;
                let mid = 1.0 - (2.0 * l - 1.0).powi(2);
                *a += k * (luma[i] - blurred[i]) * mid;
            });
        }
        if e.sharpness > 0.0 {
            let blurred = box_blur(&luma, w, h, ((long / 1600.0).round() as usize).max(1));
            let k = e.sharpness / 100.0 * 2.0;
            add.par_iter_mut().enumerate().for_each(|(i, a)| *a += k * (luma[i] - blurred[i]));
        }
        img.par_chunks_mut(w * 4).enumerate().for_each(|(y, row)| {
            for (x, px) in row.chunks_exact_mut(4).enumerate() {
                let d = add[y * w + x];
                for k in 0..3 {
                    px[k] = (px[k] as f32 + d).round().clamp(0.0, 255.0) as u8;
                }
            }
        });
    }

    if e.vignette != 0.0 {
        let v = e.vignette / 100.0;
        let (cx, cy) = (w as f32 / 2.0, h as f32 / 2.0);
        let r0 = (cx * cx + cy * cy).sqrt();
        img.par_chunks_mut(w * 4).enumerate().for_each(|(y, row)| {
            for (x, px) in row.chunks_exact_mut(4).enumerate() {
                let r = (((x as f32 - cx).powi(2) + (y as f32 - cy).powi(2)).sqrt() / r0).min(1.0);
                let t = ((r - 0.35) / 0.65).clamp(0.0, 1.0);
                let f = 1.0 + v * 0.85 * t * t * (3.0 - 2.0 * t);
                for k in 0..3 {
                    px[k] = (px[k] as f32 * f).round().clamp(0.0, 255.0) as u8;
                }
            }
        });
    }
}

/// Three passes of a box blur: close to a Gaussian, at any radius, fast.
fn box_blur(src: &[f32], w: usize, h: usize, r: usize) -> Vec<f32> {
    let mut a = src.to_vec();
    let mut b = vec![0.0f32; w * h];
    for _ in 0..3 {
        // Rows.
        b.par_chunks_mut(w).zip(a.par_chunks(w)).for_each(|(out, row)| blur_line(row, out, r));
        // Columns: transpose, blur rows, transpose back.
        let t = transpose(&b, w, h);
        let mut t2 = vec![0.0f32; w * h];
        t2.par_chunks_mut(h).zip(t.par_chunks(h)).for_each(|(out, col)| blur_line(col, out, r));
        a = transpose(&t2, h, w);
    }
    a
}

fn blur_line(src: &[f32], out: &mut [f32], r: usize) {
    let n = src.len() as isize;
    let r = r as isize;
    let at = |i: isize| src[i.clamp(0, n - 1) as usize];
    let mut sum: f32 = (-r..=r).map(at).sum();
    let div = (2 * r + 1) as f32;
    for i in 0..n {
        out[i as usize] = sum / div;
        sum += at(i + r + 1) - at(i - r);
    }
}

fn transpose(src: &[f32], w: usize, h: usize) -> Vec<f32> {
    let mut out = vec![0.0f32; w * h];
    out.par_chunks_mut(h).enumerate().for_each(|(x, col)| {
        for y in 0..h {
            col[y] = src[y * w + x];
        }
    });
    out
}

/// Brightness histogram of `img`, 256 bins scaled so the tallest is 1.
pub fn histogram(img: &RgbaImage) -> Vec<f32> {
    let mut bins = vec![0u32; 256];
    for p in img.pixels().step_by(3) {
        let l = (0.2126 * p[0] as f32 + 0.7152 * p[1] as f32 + 0.0722 * p[2] as f32) as usize;
        bins[l.min(255)] += 1;
    }
    let max = bins.iter().copied().max().unwrap_or(1).max(1) as f32;
    bins.into_iter().map(|b| (b as f32 / max).sqrt()).collect()
}

/// Whether UniView can write `path`'s format.
pub fn can_write(path: &Path) -> bool {
    image::ImageFormat::from_path(path).is_ok_and(|f| f.can_write() && f != image::ImageFormat::Gif)
}

/// Reads the full-size original at `src`, applies `e` and writes the result
/// to `dest` (through a temporary file, so a failed save never leaves half a
/// picture). Keeps the photo's EXIF details where the format allows.
pub fn save(src: &Path, e: &Edits, dest: &Path) -> Result<(), String> {
    let mut reader = ImageReader::open(src).map_err(|e| e.to_string())?.with_guessed_format().map_err(|e| e.to_string())?;
    reader.no_limits();
    let mut decoder = reader.into_decoder().map_err(|e| e.to_string())?;
    let orientation = decoder.orientation().unwrap_or(image::metadata::Orientation::NoTransforms);
    let mut exif = decoder.exif_metadata().ok().flatten();
    let mut img = DynamicImage::from_decoder(decoder).map_err(|e| e.to_string())?;
    img.apply_orientation(orientation);
    let out = render(&img.into_rgba8(), e, true);
    // The picture is now upright: its EXIF must no longer say to turn it.
    if let Some(x) = &mut exif {
        let _ = image::metadata::Orientation::remove_from_exif_chunk(x);
    }

    let format = image::ImageFormat::from_path(dest).map_err(|_| "UniView can't save in that format.".to_string())?;
    let tmp = dest.with_extension(format!("uniview-saving.{}", dest.extension().and_then(|x| x.to_str()).unwrap_or("tmp")));
    let result = (|| -> Result<(), String> {
        let file = std::io::BufWriter::new(std::fs::File::create(&tmp).map_err(|e| e.to_string())?);
        match format {
            image::ImageFormat::Jpeg => {
                let rgb = DynamicImage::ImageRgba8(out).into_rgb8();
                let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(file, 95);
                if let Some(x) = exif {
                    let _ = enc.set_exif_metadata(x);
                }
                enc.write_image(rgb.as_raw(), rgb.width(), rgb.height(), image::ExtendedColorType::Rgb8).map_err(|e| e.to_string())
            }
            image::ImageFormat::Png => {
                let mut enc = image::codecs::png::PngEncoder::new(file);
                if let Some(x) = exif {
                    let _ = enc.set_exif_metadata(x);
                }
                enc.write_image(out.as_raw(), out.width(), out.height(), image::ExtendedColorType::Rgba8).map_err(|e| e.to_string())
            }
            f => {
                drop(file);
                let img = DynamicImage::ImageRgba8(out);
                // Formats without transparency get the picture without it.
                let img = if matches!(f, image::ImageFormat::Bmp | image::ImageFormat::Pnm) { DynamicImage::ImageRgb8(img.into_rgb8()) } else { img };
                img.save_with_format(&tmp, f).map_err(|e| e.to_string())
            }
        }
    })();
    if let Err(err) = result {
        let _ = std::fs::remove_file(&tmp);
        return Err(err);
    }
    std::fs::rename(&tmp, dest).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        e.to_string()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gradient() -> RgbaImage {
        RgbaImage::from_fn(64, 32, |x, y| image::Rgba([(x * 4) as u8, (y * 8) as u8, 128, 255]))
    }

    #[test]
    fn no_edits_change_nothing() {
        let img = gradient();
        assert_eq!(render(&img, &Edits::default(), true), img);
    }

    #[test]
    fn turning_and_cropping_change_the_size() {
        let e = Edits { quarter_turns: 1, crop: Some([0.0, 0.0, 0.5, 0.5]), ..Default::default() };
        let out = render(&gradient(), &e, true);
        assert_eq!((out.width(), out.height()), (16, 32));
        assert_eq!(render(&gradient(), &e, false).dimensions(), (32, 64));
    }

    #[test]
    fn exposure_and_brightness_brighten() {
        let img = gradient();
        let mean = |i: &RgbaImage| i.pixels().map(|p| p[0] as u32 + p[1] as u32 + p[2] as u32).sum::<u32>();
        for e in [Edits { exposure: 50.0, ..Default::default() }, Edits { brightness: 50.0, ..Default::default() }, Edits { shadows: 60.0, ..Default::default() }] {
            assert!(mean(&render(&img, &e, true)) > mean(&img), "{e:?}");
        }
        let dark = Edits { exposure: -50.0, ..Default::default() };
        assert!(mean(&render(&img, &dark, true)) < mean(&img));
    }

    #[test]
    fn saturation_zero_is_grey_and_curves_follow_points() {
        let e = Edits { saturation: -100.0, ..Default::default() };
        let out = render(&gradient(), &e, true);
        assert!(out.pixels().all(|p| p[0].abs_diff(p[1]) <= 1 && p[1].abs_diff(p[2]) <= 1));
        let c = Curve(vec![[0.0, 0.0], [0.5, 0.75], [1.0, 1.0]]);
        let t = c.table();
        assert!((t[128] - 0.75).abs() < 0.02 && t[0] == 0.0 && (t[255] - 1.0).abs() < 1e-6);
        assert!(t.windows(2).all(|w| w[1] >= w[0]));
    }

    #[test]
    fn straightening_keeps_the_size_and_fills_corners() {
        let img = RgbaImage::from_pixel(80, 40, image::Rgba([200, 100, 50, 255]));
        let out = render(&img, &Edits { straighten: 12.0, ..Default::default() }, true);
        assert_eq!(out.dimensions(), (80, 40));
        assert_eq!(out.get_pixel(0, 0).0, [200, 100, 50, 255]);
    }

    #[test]
    fn saving_writes_an_edited_copy_and_keeps_the_original() {
        let dir = std::env::temp_dir().join(format!("uniview-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let src = dir.join("a.png");
        gradient().save(&src).unwrap();
        let dest = dir.join("b.jpg");
        save(&src, &Edits { quarter_turns: 1, ..Default::default() }, &dest).unwrap();
        let saved = image::open(&dest).unwrap();
        assert_eq!((saved.width(), saved.height()), (32, 64));
        assert_eq!(image::open(&src).unwrap().width(), 64);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
