//! UniSafe's look: the UniApps design language, taken from UniView. Dark green
//! carries the structure, golden yellow marks whatever is active or interactive.

use crate::text;
use eframe::egui::{self, Color32, CornerRadius, CursorIcon, Rect, Response, Sense, Stroke, StrokeKind, Vec2};

/// Very dark green (UniSafe uses the darker background, like UniTV had).
pub const CANVAS: Color32 = Color32::from_rgb(0x06, 0x12, 0x0E);
pub const SURFACE: Color32 = Color32::from_rgb(0x0F, 0x3D, 0x2E);
pub const RAISED: Color32 = Color32::from_rgb(0x14, 0x5A, 0x42);
pub const HOVER: Color32 = Color32::from_rgb(0x1C, 0x6E, 0x51);
pub const GOLD: Color32 = Color32::from_rgb(0xD4, 0xA7, 0x2C);
pub const GOLD_BRIGHT: Color32 = Color32::from_rgb(0xF2, 0xC9, 0x4C);
pub const GOLD_DEEP: Color32 = Color32::from_rgb(0x9C, 0x7A, 0x1E);
pub const TEXT: Color32 = Color32::from_rgb(0xF3, 0xEB, 0xD3);
pub const MUTED: Color32 = Color32::from_rgb(0x8F, 0xAE, 0x9E);
/// Panel borders: gold.deep at 60%.
pub const BORDER: Color32 = Color32::from_rgba_premultiplied(0x5E, 0x49, 0x12, 0x99);

/// egui's own widgets (text fields, menus, scroll bars) in the same colors.
pub fn apply(ctx: &egui::Context) {
    text::install_fonts(ctx);
    let mut v = egui::Visuals::dark();
    v.override_text_color = Some(TEXT);
    v.panel_fill = CANVAS;
    v.window_fill = SURFACE;
    v.window_stroke = Stroke::new(1.0_f32, GOLD_DEEP);
    v.window_corner_radius = CornerRadius::same(10);
    v.menu_corner_radius = CornerRadius::same(10);
    v.extreme_bg_color = CANVAS;
    v.faint_bg_color = RAISED;
    v.hyperlink_color = GOLD;
    v.selection.bg_fill = GOLD_DEEP;
    v.selection.stroke = Stroke::new(1.0_f32, GOLD_BRIGHT);
    v.text_cursor.stroke = Stroke::new(2.0_f32, GOLD);
    let w = &mut v.widgets;
    w.noninteractive.bg_fill = SURFACE;
    w.noninteractive.weak_bg_fill = SURFACE;
    w.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER);
    w.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT);
    for (state, fill, line) in [
        (&mut w.inactive, RAISED, Stroke::NONE),
        (&mut w.hovered, HOVER, Stroke::new(1.0_f32, GOLD)),
        (&mut w.active, GOLD_DEEP, Stroke::new(1.0_f32, GOLD_DEEP)),
        (&mut w.open, RAISED, Stroke::new(1.0_f32, GOLD)),
    ] {
        state.bg_fill = fill;
        state.weak_bg_fill = fill;
        state.bg_stroke = line;
        state.fg_stroke = Stroke::new(1.5_f32, TEXT);
        state.corner_radius = CornerRadius::same(6);
        state.expansion = 0.0;
    }
    ctx.set_visuals(v);
    ctx.style_mut(|s| {
        s.spacing.button_padding = Vec2::new(10.0, 6.0);
        s.spacing.item_spacing = Vec2::new(10.0, 10.0);
        for (style, size) in [
            (egui::TextStyle::Body, 14.0),
            (egui::TextStyle::Button, 14.0),
            (egui::TextStyle::Small, 12.0),
            (egui::TextStyle::Heading, 18.0),
        ] {
            if let Some(font) = s.text_styles.get_mut(&style) {
                font.size = size;
            }
        }
    });
}

#[derive(Clone, Copy, PartialEq)]
#[allow(dead_code)] // the same set of looks as the other UniApps
pub enum Look {
    /// UniView primary action: raised fill, gold outline, gold.bright label.
    Primary,
    /// Raised fill, ivory label, gold outline only on hover.
    Plain,
    /// Finished: gold.deep fill, ivory label.
    Done,
    /// Failed: raised fill, gold.deep outline, gold.bright label.
    Failed,
}

/// A button in one of the `Look`s, optionally with a progress bar along its
/// bottom edge (`Some(None)` = still working, size unknown).
pub fn action_button(
    ui: &mut egui::Ui,
    size: Vec2,
    label: &str,
    look: Look,
    progress: Option<Option<f32>>,
    enabled: bool,
) -> Response {
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(size, sense);
    let hovered = enabled && resp.hovered();
    let pressed = enabled && resp.is_pointer_button_down_on();
    let (mut fill, mut line, mut color) = match look {
        Look::Primary => (RAISED, GOLD, GOLD_BRIGHT),
        Look::Plain => (RAISED, if hovered { GOLD } else { Color32::TRANSPARENT }, TEXT),
        Look::Done => (GOLD_DEEP, Color32::TRANSPARENT, TEXT),
        Look::Failed => (RAISED, GOLD_DEEP, GOLD_BRIGHT),
    };
    if hovered && matches!(look, Look::Primary | Look::Plain | Look::Failed) {
        fill = HOVER;
    }
    if pressed {
        fill = GOLD_DEEP;
        color = TEXT;
    }
    if !enabled && progress.is_none() {
        color = color.gamma_multiply(0.6);
        line = line.gamma_multiply(0.6);
    }
    let p = ui.painter();
    p.rect(rect, 6, fill, Stroke::new(1.0_f32, line), StrokeKind::Inside);
    if let Some(fraction) = progress {
        let bar = Rect::from_min_max(egui::pos2(rect.left() + 1.0, rect.bottom() - 4.0), egui::pos2(rect.right() - 1.0, rect.bottom() - 1.0));
        p.rect_filled(bar, 0, CANVAS.gamma_multiply(0.5));
        let filled = match fraction {
            Some(f) => Rect::from_min_max(bar.min, egui::pos2(bar.left() + bar.width() * f.clamp(0.0, 1.0), bar.bottom())),
            None => {
                // Still working: a short bar sweeping across.
                let t = (ui.input(|i| i.time) * 0.9).fract() as f32;
                let w = bar.width() * 0.35;
                let x = bar.left() - w + (bar.width() + w) * t;
                Rect::from_min_max(egui::pos2(x.max(bar.left()), bar.top()), egui::pos2((x + w).min(bar.right()), bar.bottom()))
            }
        };
        p.rect_filled(filled, 0, GOLD_BRIGHT);
        ui.ctx().request_repaint();
    }
    let galley = p.layout_no_wrap(label.to_string(), text::semibold(if size.y >= 48.0 { 16.0 } else { 14.0 }), color);
    let clip = rect.shrink2(Vec2::new(8.0, 0.0));
    p.with_clip_rect(clip).galley(rect.center() - galley.size() / 2.0, galley, color);
    if enabled {
        resp.on_hover_cursor(CursorIcon::PointingHand)
    } else {
        resp
    }
}

/// Draws `tex` filling `rect`, cropped to keep its shape, with rounded corners.
pub fn image_cover(p: &egui::Painter, rect: Rect, tex: &egui::TextureHandle, radius: CornerRadius) {
    let [w, h] = tex.size();
    let (img, frame) = (w as f32 / h.max(1) as f32, rect.width() / rect.height().max(1.0));
    let uv = if img > frame {
        let keep = frame / img;
        Rect::from_min_max(egui::pos2((1.0 - keep) / 2.0, 0.0), egui::pos2((1.0 + keep) / 2.0, 1.0))
    } else {
        let keep = img / frame;
        Rect::from_min_max(egui::pos2(0.0, (1.0 - keep) / 2.0), egui::pos2(1.0, (1.0 + keep) / 2.0))
    };
    p.add(egui::epaint::RectShape::filled(rect, radius, Color32::WHITE).with_texture(tex.id(), uv));
}
