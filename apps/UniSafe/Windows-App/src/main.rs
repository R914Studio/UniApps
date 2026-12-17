//! UniSafe for Windows: an encrypted protected folder with two hidden safes
//! and a wipe password. See ../docs/specification.md.

#![windows_subsystem = "windows"]

mod app;
mod clipboard;
mod container;
mod crypto;
mod drive;
mod dragout;
mod explorer;
mod fs;
mod icons;
mod safe;
mod settings;
mod shred;
mod text;
mod theme;
mod transfer;
mod vault;
mod video;

pub const GB: u64 = 1024 * 1024 * 1024;

fn main() -> eframe::Result<()> {
    // The installer runs `unisafe --setup` to set up the safe. If a safe is
    // already set up (reinstalling), there's nothing to do.
    // The uninstaller runs `unisafe --destroy-safe` when asked to delete the
    // safe permanently: the safe file is overwritten with random data, then
    // deleted, and UniSafe's settings are removed. Exit code 0 = destroyed,
    // 2 = the safe file wasn't there (e.g. a USB stick not connected).
    if std::env::args().any(|a| a == "--destroy-safe") {
        let code = match settings::Settings::load().safe_path {
            Some(p) if p.exists() => match safe::destroy_file(&p, &mut |_| {}) {
                Ok(()) => 0,
                Err(_) => 1,
            },
            _ => 2,
        };
        let _ = std::fs::remove_dir_all(settings::dir());
        std::process::exit(code);
    }
    let setup = std::env::args().any(|a| a == "--setup");
    if setup && settings::Settings::load().safe_path.is_some_and(|p| p.exists()) {
        return Ok(());
    }
    let viewport = eframe::egui::ViewportBuilder::default()
        .with_title("UniSafe")
        .with_icon(eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png")).expect("valid app icon"))
        .with_drag_and_drop(true)
        .with_transparent(true);
    // Setup (from the installer) is a normal window; the password screen is a
    // small borderless glass panel floating on the desktop.
    let viewport = if setup {
        viewport.with_inner_size([960.0, 600.0]).with_min_inner_size([640.0, 480.0])
    } else {
        viewport.with_inner_size([360.0, 480.0]).with_decorations(false).with_resizable(false)
    };
    let options = eframe::NativeOptions { viewport, centered: true, ..Default::default() };
    eframe::run_native("UniSafe", options, Box::new(move |cc| Ok(Box::new(app::App::new(cc, setup)))))
}
