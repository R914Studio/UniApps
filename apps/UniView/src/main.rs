// No console window in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod decode;
mod edit;
mod editor;
mod icons;
mod library;
mod loader;
mod settings;
mod theme;

use std::sync::Arc;

use eframe::egui;

fn window_icon() -> egui::IconData {
    use resvg::{tiny_skia, usvg};
    let svg = include_bytes!("../assets/logo/uniview-icon.svg");
    let tree = usvg::Tree::from_data(svg, &usvg::Options::default()).expect("logo");
    let size = 64;
    let mut pixmap = tiny_skia::Pixmap::new(size, size).expect("pixmap");
    let scale = size as f32 / tree.size().width();
    resvg::render(&tree, tiny_skia::Transform::from_scale(scale, scale), &mut pixmap.as_mut());
    egui::IconData { rgba: pixmap.take_demultiplied(), width: size, height: size }
}

fn main() -> eframe::Result {
    let start_path = std::env::args_os().nth(1).map(std::path::PathBuf::from);

    let options = eframe::NativeOptions {
        renderer: eframe::Renderer::Wgpu,
        viewport: egui::ViewportBuilder::default()
            .with_title("UniView")
            .with_app_id("UniView")
            .with_inner_size([1280.0, 820.0])
            .with_min_inner_size([480.0, 320.0])
            .with_drag_and_drop(true)
            .with_icon(Arc::new(window_icon())),
        centered: true,
        ..Default::default()
    };

    eframe::run_native(
        "UniView",
        options,
        Box::new(move |cc| Ok(Box::new(app::UniView::new(cc, start_path)))),
    )
}
