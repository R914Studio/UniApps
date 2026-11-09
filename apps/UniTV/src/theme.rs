//! Colors and hand-drawn widgets of the app's look (dark, pink accent from the logo).

use crate::icons::{self, Icon};
use crate::text;
use eframe::egui::{
    self, text::LayoutJob, Color32, CornerRadius, CursorIcon, FontId, Galley, Painter, Rect, Response, Sense,
    Stroke, StrokeKind, Vec2,
};
use std::ops::RangeInclusive;
use std::sync::Arc;

pub const BG: Color32 = Color32::from_rgb(0x0E, 0x0F, 0x12);
/// Header and channel list.
pub const SURFACE: Color32 = Color32::from_rgb(0x12, 0x14, 0x19);
/// Cards: the player controls, quick switch tiles, dialogs.
pub const CARD: Color32 = Color32::from_rgb(0x16, 0x18, 0x1D);
pub const RAISED: Color32 = Color32::from_rgb(0x1F, 0x22, 0x29);
pub const LINE: Color32 = Color32::from_rgb(0x22, 0x25, 0x2C);
pub const LINE_STRONG: Color32 = Color32::from_rgb(0x2A, 0x2E, 0x37);
pub const LINE_STRONGER: Color32 = Color32::from_rgb(0x3A, 0x3F, 0x4A);
pub const TEXT: Color32 = Color32::from_rgb(0xEC, 0xEE, 0xF2);
pub const MUTED: Color32 = Color32::from_rgb(0x9A, 0xA1, 0xAE);
pub const DISABLED: Color32 = Color32::from_rgb(0x5A, 0x60, 0x6C);
/// The pink at the middle of the logo's purple -> pink -> orange gradient.
pub const ACCENT: Color32 = Color32::from_rgb(0xF0, 0x52, 0xD8);
pub const ACCENT_HOVER: Color32 = Color32::from_rgb(0xFF, 0x7A, 0xE2);
pub const LIVE: Color32 = Color32::from_rgb(0xD9, 0x2D, 0x33);
pub const SELECTED_BG: Color32 = Color32::from_rgb(0x2A, 0x17, 0x2E);
pub const SELECTED_LINE: Color32 = Color32::from_rgb(0x5E, 0x2C, 0x63);

/// egui's own widgets (dialogs, menus, text fields) in the same colors.
pub fn apply(ctx: &egui::Context) {
    let mut v = egui::Visuals::dark();
    v.panel_fill = BG;
    v.window_fill = CARD;
    v.window_stroke = Stroke::new(1.0_f32, LINE_STRONG);
    v.window_corner_radius = CornerRadius::same(14);
    v.menu_corner_radius = CornerRadius::same(10);
    v.extreme_bg_color = BG;
    v.faint_bg_color = SURFACE;
    v.code_bg_color = RAISED;
    v.hyperlink_color = ACCENT_HOVER;
    v.selection.bg_fill = SELECTED_LINE;
    v.selection.stroke = Stroke::new(1.0_f32, ACCENT);
    v.text_cursor.stroke = Stroke::new(2.0_f32, ACCENT);
    let w = &mut v.widgets;
    w.noninteractive.bg_fill = CARD;
    w.noninteractive.weak_bg_fill = CARD;
    w.noninteractive.bg_stroke = Stroke::new(1.0_f32, LINE);
    w.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT);
    for (state, fill, line) in [
        (&mut w.inactive, RAISED, Stroke::NONE),
        (&mut w.hovered, LINE_STRONG, Stroke::new(1.0_f32, LINE_STRONGER)),
        (&mut w.active, LINE_STRONGER, Stroke::new(1.0_f32, LINE_STRONGER)),
        (&mut w.open, RAISED, Stroke::new(1.0_f32, LINE_STRONG)),
    ] {
        state.bg_fill = fill;
        state.weak_bg_fill = fill;
        state.bg_stroke = line;
        state.fg_stroke = Stroke::new(1.5_f32, TEXT);
        state.corner_radius = CornerRadius::same(8);
        state.expansion = 0.0;
    }
    ctx.set_visuals(v);
    ctx.style_mut(|s| {
        s.spacing.button_padding = Vec2::new(10.0, 5.0);
        s.spacing.item_spacing = Vec2::new(8.0, 8.0);
        for (style, size) in [
            (egui::TextStyle::Body, 14.0),
            (egui::TextStyle::Button, 14.0),
            (egui::TextStyle::Small, 12.0),
            (egui::TextStyle::Heading, 17.0),
        ] {
            if let Some(font) = s.text_styles.get_mut(&style) {
                font.size = size;
            }
        }
    });
}

/// A single- or `rows`-line text, cut with "…" to fit `width`.
pub fn fit_text(painter: &Painter, s: &str, font: FontId, color: Color32, width: f32, rows: usize) -> Arc<Galley> {
    let mut job = LayoutJob::simple(text::display(s).into_owned(), font, color, width.max(1.0));
    job.wrap.max_rows = rows;
    job.wrap.break_anywhere = rows == 1;
    job.wrap.overflow_character = Some('…');
    painter.layout_job(job)
}

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    /// Dark fill with a border (header and secondary buttons).
    Outline,
    /// Lighter fill, no border (rewind / forward / stop).
    Soft,
    /// Only a hover background (icon buttons by the volume).
    Ghost,
}

/// A rounded button with an optional icon before and/or after `label`.
/// An empty label makes a square icon button.
pub fn button(
    ui: &mut egui::Ui,
    kind: Kind,
    lead: Option<Icon>,
    label: &str,
    trail: Option<Icon>,
    height: f32,
    enabled: bool,
) -> Response {
    wide_button(ui, kind, lead, label, trail, height, enabled, 0.0)
}

/// `button`, at least `min_width` wide (content stays centred).
#[allow(clippy::too_many_arguments)]
pub fn wide_button(
    ui: &mut egui::Ui,
    kind: Kind,
    lead: Option<Icon>,
    label: &str,
    trail: Option<Icon>,
    height: f32,
    enabled: bool,
    min_width: f32,
) -> Response {
    let font = if height < 40.0 { text::semibold(12.0) } else { text::regular(14.0) };
    let color = if enabled { TEXT } else { DISABLED };
    let galley = (!label.is_empty()).then(|| ui.painter().layout_no_wrap(label.to_string(), font, color));
    let icon = 18.0;
    let icons = [lead, trail].iter().flatten().count() as f32;
    let content = icons * icon
        + galley.as_ref().map_or(0.0, |g| g.size().x)
        + if galley.is_some() { icons * 6.0 } else { 0.0 };
    let width = if galley.is_none() { height } else { content + if icons > 0.0 { 24.0 } else { 28.0 } };
    let width = width.max(min_width);
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, height), sense);
    let hovered = enabled && resp.hovered();
    let pressed = enabled && resp.is_pointer_button_down_on();
    let (fill, line) = match kind {
        Kind::Outline => (if hovered { RAISED } else { CARD }, LINE_STRONG),
        Kind::Soft => (if hovered { LINE_STRONG } else { RAISED }, Color32::TRANSPARENT),
        Kind::Ghost => (if hovered { RAISED } else { Color32::TRANSPARENT }, Color32::TRANSPARENT),
    };
    let fill = if pressed { LINE_STRONGER } else { fill };
    let radius = if height < 40.0 { 8 } else { 10 };
    let painter = ui.painter();
    painter.rect(rect, radius, fill, Stroke::new(1.0_f32, line), StrokeKind::Inside);
    let mut x = rect.center().x - content / 2.0;
    let y = rect.center().y;
    let draw_icon = |x: &mut f32, ic: Icon| {
        icons::paint(painter, Rect::from_center_size(egui::pos2(*x + icon / 2.0, y), Vec2::splat(icon - 2.0)), ic, color);
        *x += icon + 6.0;
    };
    if let Some(ic) = lead {
        draw_icon(&mut x, ic);
    }
    if let Some(g) = galley {
        let w = g.size().x;
        painter.galley(egui::pos2(x, y - g.size().y / 2.0), g, color);
        x += w + 6.0;
    }
    if let Some(ic) = trail {
        draw_icon(&mut x, ic);
    }
    if enabled {
        resp.on_hover_cursor(CursorIcon::PointingHand)
    } else {
        resp
    }
}

/// The big round accent play / pause button.
pub fn play_button(ui: &mut egui::Ui, paused: bool, enabled: bool) -> Response {
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(52.0), sense);
    let fill = match (enabled, resp.hovered()) {
        (false, _) => RAISED,
        (true, true) => ACCENT_HOVER,
        (true, false) => ACCENT,
    };
    ui.painter().circle_filled(rect.center(), 26.0, fill);
    let icon = if paused { Icon::Play } else { Icon::Pause };
    let nudge = if paused { Vec2::new(1.5, 0.0) } else { Vec2::ZERO };
    let color = if enabled { BG } else { DISABLED };
    icons::paint(ui.painter(), Rect::from_center_size(rect.center() + nudge, Vec2::splat(20.0)), icon, color);
    if enabled {
        resp.on_hover_cursor(CursorIcon::PointingHand)
    } else {
        resp
    }
}

/// A thin track with an accent fill and a white knob. Clicking or dragging
/// sets `value`; the response is marked changed when it does.
pub fn track_slider(ui: &mut egui::Ui, value: &mut f32, range: RangeInclusive<f32>, width: f32) -> Response {
    let (rect, mut resp) = ui.allocate_exact_size(Vec2::new(width.max(40.0), 24.0), Sense::click_and_drag());
    let track = Rect::from_center_size(rect.center(), Vec2::new(rect.width() - 14.0, 4.0));
    let (lo, hi) = (*range.start(), *range.end());
    if let Some(pos) = resp.interact_pointer_pos() {
        if resp.dragged() || resp.clicked() || resp.is_pointer_button_down_on() {
            let t = ((pos.x - track.left()) / track.width()).clamp(0.0, 1.0);
            let new = lo + t * (hi - lo);
            if new != *value {
                *value = new;
                resp.mark_changed();
            }
        }
    }
    let t = if hi > lo { ((*value - lo) / (hi - lo)).clamp(0.0, 1.0) } else { 1.0 };
    let knob_x = track.left() + t * track.width();
    let painter = ui.painter();
    painter.rect_filled(track, 2, LINE_STRONG);
    painter.rect_filled(Rect::from_min_max(track.min, egui::pos2(knob_x, track.max.y)), 2, ACCENT);
    let r = if resp.hovered() || resp.dragged() { 8.0 } else { 7.0 };
    painter.circle_filled(egui::pos2(knob_x, track.center().y), r, Color32::WHITE);
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

