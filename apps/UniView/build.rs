//! Build script: renders the SVG logo into a multi-size .ico and embeds it
//! (plus version info) into the Windows executable.

use std::{env, fs, path::PathBuf};

fn render_svg(svg: &[u8], size: u32) -> Vec<u8> {
    use resvg::{tiny_skia, usvg};
    let tree = usvg::Tree::from_data(svg, &usvg::Options::default()).expect("valid logo SVG");
    let mut pixmap = tiny_skia::Pixmap::new(size, size).expect("pixmap");
    let scale = size as f32 / tree.size().width();
    resvg::render(&tree, tiny_skia::Transform::from_scale(scale, scale), &mut pixmap.as_mut());
    pixmap.take_demultiplied()
}

fn main() {
    println!("cargo:rerun-if-changed=assets/logo");
    println!("cargo:rerun-if-changed=build.rs");

    let main_svg = fs::read("assets/logo/uniview-icon.svg").expect("main icon");
    let small_svg = fs::read("assets/logo/uniview-icon-small.svg").expect("small icon");

    let mut dir = ico::IconDir::new(ico::ResourceType::Icon);
    for (svg, size) in [
        (&small_svg, 16),
        (&small_svg, 24),
        (&small_svg, 32),
        (&main_svg, 48),
        (&main_svg, 64),
        (&main_svg, 128),
        (&main_svg, 256),
    ] {
        let image = ico::IconImage::from_rgba_data(size, size, render_svg(svg, size));
        dir.add_entry(ico::IconDirEntry::encode(&image).expect("encode icon"));
    }

    let out = PathBuf::from(env::var("OUT_DIR").unwrap()).join("uniview.ico");
    dir.write(fs::File::create(&out).expect("create ico")).expect("write ico");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon(out.to_str().unwrap());
        res.set("FileDescription", "UniView image viewer");
        res.set("ProductName", "UniView");
        if let Err(e) = res.compile() {
            // A missing resource compiler must not block the build; the window icon
            // is still set at runtime.
            println!("cargo:warning=could not embed exe icon: {e}");
        }
    }
}
