//! Generates the installer artwork from the logo SVGs:
//!   uniview.ico                      setup / uninstall icon
//!   wizard-large-{100,150,200}.bmp   left-hand panel of the welcome/finish pages
//!   wizard-small-{100,150,200}.bmp   badge in the top-right of the inner pages
//!
//! Usage: cargo run --release --example installer_art -- <output dir>

use std::{env, fs, path::PathBuf};

use image::{Rgb, RgbImage, RgbaImage};
use resvg::{tiny_skia, usvg};

const MAIN_SVG: &[u8] = include_bytes!("../assets/logo/uniview-icon.svg");
const SMALL_SVG: &[u8] = include_bytes!("../assets/logo/uniview-icon-small.svg");

const TOP: [u8; 3] = [0x14, 0x5A, 0x42];
const BOTTOM: [u8; 3] = [0x0A, 0x1F, 0x19];
const SURFACE: [u8; 3] = [0x0F, 0x3D, 0x2E];
const GOLD: [u8; 3] = [0xD4, 0xA7, 0x2C];

fn render(svg: &[u8], size: u32) -> RgbaImage {
    let tree = usvg::Tree::from_data(svg, &usvg::Options::default()).expect("logo svg");
    let mut pixmap = tiny_skia::Pixmap::new(size, size).expect("pixmap");
    let scale = size as f32 / tree.size().width();
    resvg::render(&tree, tiny_skia::Transform::from_scale(scale, scale), &mut pixmap.as_mut());
    RgbaImage::from_raw(size, size, pixmap.take_demultiplied()).expect("rgba")
}

fn blend_onto(bg: &mut RgbImage, fg: &RgbaImage, x0: u32, y0: u32) {
    for (x, y, px) in fg.enumerate_pixels() {
        let (bx, by) = (x0 + x, y0 + y);
        if bx >= bg.width() || by >= bg.height() {
            continue;
        }
        let a = px[3] as f32 / 255.0;
        let dst = bg.get_pixel_mut(bx, by);
        for c in 0..3 {
            dst[c] = (px[c] as f32 * a + dst[c] as f32 * (1.0 - a)).round() as u8;
        }
    }
}

fn large(scale: f32) -> RgbImage {
    let (w, h) = ((164.0 * scale).round() as u32, (314.0 * scale).round() as u32);
    let mut img = RgbImage::from_fn(w, h, |_, y| {
        let t = y as f32 / (h - 1) as f32;
        Rgb(std::array::from_fn(|c| (TOP[c] as f32 + (BOTTOM[c] as f32 - TOP[c] as f32) * t).round() as u8))
    });
    let logo = (w as f32 * 0.70).round() as u32;
    blend_onto(&mut img, &render(MAIN_SVG, logo), (w - logo) / 2, (h as f32 * 0.36) as u32 - logo / 2);
    // thin gold rule under the logo
    let (ly, lw) = ((h as f32 * 0.36) as u32 + logo / 2 + (14.0 * scale) as u32, (w as f32 * 0.36) as u32);
    for y in ly..ly + (2.0 * scale).max(1.0) as u32 {
        for x in (w - lw) / 2..(w + lw) / 2 {
            img.put_pixel(x, y, Rgb(GOLD));
        }
    }
    img
}

fn small(scale: f32) -> RgbImage {
    let s = (55.0 * scale).round() as u32;
    let mut img = RgbImage::from_pixel(s, s, Rgb(SURFACE));
    blend_onto(&mut img, &render(SMALL_SVG, s), 0, 0);
    img
}

fn main() {
    let out = PathBuf::from(env::args().nth(1).unwrap_or_else(|| "installer/build".into()));
    fs::create_dir_all(&out).expect("create output dir");

    for (pct, scale) in [(100, 1.0), (150, 1.5), (200, 2.0)] {
        large(scale).save(out.join(format!("wizard-large-{pct}.bmp"))).expect("save large");
        small(scale).save(out.join(format!("wizard-small-{pct}.bmp"))).expect("save small");
    }

    let mut dir = ico::IconDir::new(ico::ResourceType::Icon);
    for (svg, size) in [
        (SMALL_SVG, 16),
        (SMALL_SVG, 24),
        (SMALL_SVG, 32),
        (MAIN_SVG, 48),
        (MAIN_SVG, 64),
        (MAIN_SVG, 128),
        (MAIN_SVG, 256),
    ] {
        let img = ico::IconImage::from_rgba_data(size, size, render(svg, size).into_raw());
        dir.add_entry(ico::IconDirEntry::encode(&img).expect("encode icon"));
    }
    dir.write(fs::File::create(out.join("uniview.ico")).expect("ico file")).expect("write ico");
    println!("installer art written to {}", out.display());
}
