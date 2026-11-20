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
    if rows > 1 && text::has_rtl(s) {
        return fit_rtl(painter, s, font, color, width, rows);
    }
    let mut job = LayoutJob::simple(text::display(s).into_owned(), font, color, width.max(1.0));
    job.wrap.max_rows = rows;
    job.wrap.break_anywhere = rows == 1;
    job.wrap.overflow_character = Some('…');
    painter.layout_job(job)
}

/// `fit_text` for right-to-left text over several lines: the words are
/// wrapped in reading order first, then each line is put in display order
/// (reordering the whole text first would put the lines in reverse).
fn fit_rtl(painter: &Painter, s: &str, font: FontId, color: Color32, width: f32, rows: usize) -> Arc<Galley> {
    let fits = |line: &str| painter.layout_no_wrap(text::display(line).into_owned(), font.clone(), color).size().x <= width;
    let mut lines: Vec<String> = Vec::new();
    let mut words = s.split_whitespace().peekable();
    while words.peek().is_some() && lines.len() < rows {
        let mut line = String::new();
        while let Some(&w) = words.peek() {
            let candidate = if line.is_empty() { w.to_string() } else { format!("{line} {w}") };
            if !line.is_empty() && !fits(&candidate) {
                break;
            }
            line = candidate;
            words.next();
        }
        lines.push(line);
    }
    if words.peek().is_some() {
        // Cut the last line so it fits with the "…".
        let last = lines.last_mut().unwrap();
        while !last.is_empty() && !fits(&format!("{last}…")) {
            match last.rfind(' ') {
                Some(i) => last.truncate(i),
                None => last.clear(),
            }
        }
        last.push('…');
    }
    let shown: Vec<String> = lines.iter().map(|l| text::display(l).into_owned()).collect();
    let mut job = LayoutJob::simple(shown.join("\n"), font, color, f32::INFINITY);
    job.wrap.max_rows = rows;
    painter.layout_job(job)
}

/// One line of text at `pos` (top left), at most `width` wide. If it
/// doesn't fit it is cut with "…", but while `hovered` it slides left to
/// show the rest, pauses, and starts over. `id` keeps the timing per text.
#[allow(clippy::too_many_arguments)]
pub fn marquee(painter: &Painter, pos: egui::Pos2, width: f32, s: &str, font: FontId, color: Color32, hovered: bool, id: egui::Id) {
    const SPEED: f64 = 45.0;
    const PAUSE: f64 = 0.8;
    let ctx = painter.ctx().clone();
    let galley = painter.layout_no_wrap(text::display(s).into_owned(), font.clone(), color);
    if galley.size().x <= width {
        painter.galley(pos, galley, color);
        return;
    }
    if !hovered {
        ctx.data_mut(|d| d.remove::<f64>(id));
        painter.galley(pos, fit_text(painter, s, font, color, width, 1), color);
        return;
    }
    let now = ctx.input(|i| i.time);
    let start = ctx.data_mut(|d| *d.get_temp_mut_or_insert_with(id, || now));
    let overflow = (galley.size().x - width) as f64 + 6.0;
    let travel = overflow / SPEED;
    let t = (now - start) % (PAUSE + travel + PAUSE);
    let offset = ((t - PAUSE).clamp(0.0, travel) * SPEED) as f32;
    let clip = Rect::from_min_size(pos, egui::vec2(width, galley.size().y)).intersect(painter.clip_rect());
    painter.with_clip_rect(clip).galley(pos - egui::vec2(offset, 0.0), galley, color);
    ctx.request_repaint();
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


/// Darker pink fill for selected chips, tabs and rows.
pub const ACCENT_SOFT: Color32 = Color32::from_rgb(0x32, 0x16, 0x34);

/// Muted tile colors for channel initials and posters still loading.
const PLACEHOLDERS: [Color32; 7] = [
    Color32::from_rgb(0x3D, 0x22, 0x33),
    Color32::from_rgb(0x22, 0x30, 0x48),
    Color32::from_rgb(0x3A, 0x33, 0x22),
    Color32::from_rgb(0x20, 0x3A, 0x34),
    Color32::from_rgb(0x3E, 0x26, 0x26),
    Color32::from_rgb(0x2E, 0x2A, 0x48),
    Color32::from_rgb(0x2E, 0x38, 0x24),
];

/// A placeholder color that stays the same for the same `seed`.
pub fn placeholder(seed: &str) -> Color32 {
    let h = crate::xtream::fnv64(seed);
    PLACEHOLDERS[(h % PLACEHOLDERS.len() as u64) as usize]
}

/// A pill to pick a filter (categories, seasons); pink while `on`.
pub fn chip(ui: &mut egui::Ui, label: &str, on: bool) -> Response {
    let color = if on { ACCENT } else { TEXT };
    let galley = ui.painter().layout_no_wrap(text::display(label).into_owned(), text::semibold(13.0), color);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(galley.size().x + 30.0, 36.0), Sense::click());
    let (fill, line) = match (on, resp.hovered()) {
        (true, _) => (ACCENT_SOFT, SELECTED_LINE),
        (false, true) => (RAISED, LINE_STRONGER),
        (false, false) => (CARD, LINE_STRONG),
    };
    ui.painter().rect(rect, 18, fill, Stroke::new(1.0_f32, line), StrokeKind::Inside);
    ui.painter().galley(rect.center() - galley.size() / 2.0, galley, color);
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

/// A filled pink button (Watch, Play, Resume), at least `min_width` wide.
pub fn accent_button(ui: &mut egui::Ui, icon: Option<Icon>, label: &str, height: f32, min_width: f32, enabled: bool) -> Response {
    let color = if enabled { BG } else { DISABLED };
    let galley = ui.painter().layout_no_wrap(label.to_string(), text::semibold(15.0), color);
    let icon_w = if icon.is_some() { 22.0 } else { 0.0 };
    let content = galley.size().x + icon_w;
    let size = Vec2::new((content + 48.0).max(min_width), height);
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(size, sense);
    let fill = match (enabled, resp.hovered()) {
        (false, _) => RAISED,
        (true, true) => ACCENT_HOVER,
        (true, false) => ACCENT,
    };
    ui.painter().rect_filled(rect, 10, fill);
    let mut x = rect.center().x - content / 2.0;
    if let Some(ic) = icon {
        let r = Rect::from_center_size(egui::pos2(x + 7.0, rect.center().y), Vec2::splat(13.0));
        icons::paint(ui.painter(), r, ic, color);
        x += icon_w;
    }
    ui.painter().galley(egui::pos2(x, rect.center().y - galley.size().y / 2.0), galley, color);
    if enabled {
        resp.on_hover_cursor(CursorIcon::PointingHand)
    } else {
        resp
    }
}

/// A star toggle drawn in `rect` (no background): pink and filled when `on`.
pub fn star(ui: &mut egui::Ui, rect: Rect, on: bool, id: egui::Id) -> Response {
    let resp = ui.interact(rect, id, Sense::click());
    let color = match (on, resp.hovered()) {
        (true, _) => ACCENT,
        (false, true) => TEXT,
        (false, false) => MUTED,
    };
    let icon = if on { Icon::StarFilled } else { Icon::Star };
    icons::paint(ui.painter(), Rect::from_center_size(rect.center(), Vec2::splat(18.0)), icon, color);
    let tip = if on { "Remove from favourites" } else { "Add to favourites" };
    resp.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(tip)
}

/// A small rounded label, e.g. "★ 7.8", "NEW EP", "LIVE". Returns its rect.
pub fn badge(painter: &Painter, pos: egui::Pos2, label: &str, fill: Color32, color: Color32, right_aligned: bool) -> Rect {
    let galley = painter.layout_no_wrap(label.to_string(), text::bold(11.0), color);
    let size = galley.size() + Vec2::new(12.0, 6.0);
    let min = if right_aligned { pos - Vec2::new(size.x, 0.0) } else { pos };
    let rect = Rect::from_min_size(min, size);
    painter.rect_filled(rect, 5, fill);
    painter.galley(rect.min + Vec2::new(6.0, 3.0), galley, color);
    rect
}

/// A thin progress bar: pink up to `fraction`.
pub fn progress_bar(painter: &Painter, rect: Rect, fraction: f32) {
    painter.rect_filled(rect, 2, LINE_STRONG);
    let filled = Rect::from_min_max(rect.min, egui::pos2(rect.left() + rect.width() * fraction.clamp(0.0, 1.0), rect.bottom()));
    if filled.width() > 0.5 {
        painter.rect_filled(filled, 2, ACCENT);
    }
}

/// Draws `tex` filling `rect` (cropped to keep its shape), with rounded corners.
pub fn image_cover(painter: &Painter, rect: Rect, tex: &egui::TextureHandle, radius: impl Into<CornerRadius>) {
    let [w, h] = tex.size();
    let (img, frame) = (w as f32 / h.max(1) as f32, rect.width() / rect.height().max(1.0));
    let uv = if img > frame {
        let keep = frame / img;
        Rect::from_min_max(egui::pos2((1.0 - keep) / 2.0, 0.0), egui::pos2((1.0 + keep) / 2.0, 1.0))
    } else {
        let keep = img / frame;
        Rect::from_min_max(egui::pos2(0.0, (1.0 - keep) / 2.0), egui::pos2(1.0, (1.0 + keep) / 2.0))
    };
    painter.add(egui::epaint::RectShape::filled(rect, radius, Color32::WHITE).with_texture(tex.id(), uv));
}

/// Draws `tex` whole inside `rect`, centred, keeping its shape (logos).
pub fn image_contain(painter: &Painter, rect: Rect, tex: &egui::TextureHandle) {
    let [w, h] = tex.size();
    let scale = (rect.width() / w.max(1) as f32).min(rect.height() / h.max(1) as f32);
    let r = Rect::from_center_size(rect.center(), Vec2::new(w as f32, h as f32) * scale);
    painter.image(tex.id(), r, Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
}

/// A vertical fade from transparent to `color` over `rect` (under titles on posters).
pub fn fade(painter: &Painter, rect: Rect, color: Color32) {
    let mut mesh = egui::Mesh::default();
    let clear = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 0);
    mesh.colored_vertex(rect.left_top(), clear);
    mesh.colored_vertex(rect.right_top(), clear);
    mesh.colored_vertex(rect.left_bottom(), color);
    mesh.colored_vertex(rect.right_bottom(), color);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 3, 2);
    painter.add(mesh);
}
