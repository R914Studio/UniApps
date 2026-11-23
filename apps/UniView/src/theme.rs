//! UniView color scheme: dark green carries the structure, golden yellow marks
//! whatever is active or interactive. See docs/02-plan-v1.md §2.2.

use eframe::egui::{self, Color32, Stroke};

pub const CANVAS: Color32 = Color32::from_rgb(0x0A, 0x1F, 0x19);
pub const SURFACE: Color32 = Color32::from_rgb(0x0F, 0x3D, 0x2E);
pub const RAISED: Color32 = Color32::from_rgb(0x14, 0x5A, 0x42);
pub const HOVER: Color32 = Color32::from_rgb(0x1C, 0x6E, 0x51);
pub const GOLD: Color32 = Color32::from_rgb(0xD4, 0xA7, 0x2C);
pub const GOLD_BRIGHT: Color32 = Color32::from_rgb(0xF2, 0xC9, 0x4C);
pub const GOLD_DEEP: Color32 = Color32::from_rgb(0x9C, 0x7A, 0x1E);
pub const TEXT: Color32 = Color32::from_rgb(0xF3, 0xEB, 0xD3);
pub const MUTED: Color32 = Color32::from_rgb(0x8F, 0xAE, 0x9E);
/// Used only for destructive confirmations (Delete).
pub const DANGER: Color32 = Color32::from_rgb(0xA8, 0x40, 0x2E);
pub const DANGER_HOVER: Color32 = Color32::from_rgb(0xC0, 0x50, 0x3A);

pub fn apply(ctx: &egui::Context) {
    // The UI font (Ubuntu-Light) has no arrows (← →) and other symbols;
    // fall back to the bundled Hack font for those instead of showing boxes.
    let mut fonts = egui::FontDefinitions::default();
    if let Some(family) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
        family.push("Hack".to_owned());
    }
    ctx.set_fonts(fonts);

    ctx.set_theme(egui::Theme::Dark);
    ctx.all_styles_mut(|style| {
        let v = &mut style.visuals;
        v.dark_mode = true;
        v.override_text_color = Some(TEXT);
        v.panel_fill = SURFACE;
        v.window_fill = SURFACE;
        v.window_stroke = Stroke::new(1.0, GOLD_DEEP);
        v.extreme_bg_color = CANVAS;
        v.faint_bg_color = RAISED;
        v.hyperlink_color = GOLD;
        v.selection.bg_fill = GOLD_DEEP;
        v.selection.stroke = Stroke::new(1.0, GOLD_BRIGHT);

        v.widgets.noninteractive.bg_fill = SURFACE;
        v.widgets.noninteractive.weak_bg_fill = SURFACE;
        v.widgets.inactive.bg_fill = RAISED;
        v.widgets.inactive.weak_bg_fill = RAISED;
        v.widgets.hovered.bg_fill = HOVER;
        v.widgets.hovered.weak_bg_fill = HOVER;
        v.widgets.hovered.bg_stroke = Stroke::new(1.0, GOLD);
        v.widgets.active.bg_fill = GOLD_DEEP;
        v.widgets.active.weak_bg_fill = GOLD_DEEP;
    });
}

/// Multiply a color's alpha by `a` (0..=1), used for fading overlays.
pub fn fade(c: Color32, a: f32) -> Color32 {
    c.gamma_multiply(a)
}
