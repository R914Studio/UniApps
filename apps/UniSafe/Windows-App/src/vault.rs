//! The look of the password screen: a borderless, semi-transparent glass panel
//! floating on the desktop with a soft gold glow, a slow scan line, and a gold
//! vault dial turning around the padlock.

use crate::theme;
use eframe::egui::{self, pos2, vec2, Align2, Color32, CornerRadius, Mesh, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Vec2};

const RADIUS: u8 = 26;
/// The panel's glass: very dark green, slightly see-through.
const GLASS: Color32 = Color32::from_rgba_premultiplied(5, 16, 12, 222);

/// Draws the glass panel over the whole (transparent) window, lets the window
/// be dragged by it, and draws a close button. Returns the panel's rect.
pub fn glass(ui: &mut egui::Ui, ctx: &egui::Context, closable: bool) -> Rect {
    let full = ui.max_rect();
    let panel = full.shrink(12.0);
    let p = ui.painter();
    let t = ui.input(|i| i.time) as f32;

    // Soft gold glow around the edge, breathing slowly.
    let breathe = 0.75 + 0.25 * (t * 1.2).sin();
    for (i, alpha) in [10u8, 16, 24, 36].iter().enumerate() {
        let grow = (4 - i) as f32 * 2.5;
        let a = (*alpha as f32 * breathe) as u8;
        p.rect_stroke(panel.expand(grow), RADIUS as f32 + grow, Stroke::new(2.5_f32, Color32::from_rgba_unmultiplied(212, 167, 44, a)), StrokeKind::Outside);
    }
    p.rect(panel, RADIUS, GLASS, Stroke::new(1.0_f32, theme::GOLD_DEEP), StrokeKind::Inside);

    // A faint scan line sweeping down the panel.
    let y = panel.top() + ((t * 0.18).fract()) * panel.height();
    let line = Rect::from_min_max(pos2(panel.left() + 20.0, y - 1.0), pos2(panel.right() - 20.0, y + 1.0));
    fade_line(p, line, Color32::from_rgba_unmultiplied(242, 201, 76, 40));

    // Drag the window by its panel.
    let drag = ui.interact(panel, ui.id().with("drag-window"), Sense::click_and_drag());
    if drag.drag_started() {
        ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
    }

    if closable {
        let close = Rect::from_center_size(pos2(panel.right() - 26.0, panel.top() + 26.0), Vec2::splat(28.0));
        let resp = ui.interact(close, ui.id().with("close-window"), Sense::click()).on_hover_text("Close");
        let color = if resp.hovered() { theme::GOLD_BRIGHT } else { theme::MUTED };
        if resp.hovered() {
            ui.painter().circle_filled(close.center(), 14.0, Color32::from_rgba_unmultiplied(212, 167, 44, 30));
        }
        let c = close.center();
        let s = 5.0;
        let stroke = Stroke::new(1.6_f32, color);
        ui.painter().line_segment([c + vec2(-s, -s), c + vec2(s, s)], stroke);
        ui.painter().line_segment([c + vec2(s, -s), c + vec2(-s, s)], stroke);
        if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
    ctx.request_repaint();
    panel
}

/// A horizontal line that fades out towards both ends.
fn fade_line(p: &egui::Painter, rect: Rect, color: Color32) {
    let clear = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 0);
    let mut mesh = Mesh::default();
    let mid = rect.center().x;
    for (x0, x1, c0, c1) in [(rect.left(), mid, clear, color), (mid, rect.right(), color, clear)] {
        let i = mesh.vertices.len() as u32;
        mesh.colored_vertex(pos2(x0, rect.top()), c0);
        mesh.colored_vertex(pos2(x1, rect.top()), c1);
        mesh.colored_vertex(pos2(x0, rect.bottom()), c0);
        mesh.colored_vertex(pos2(x1, rect.bottom()), c1);
        mesh.add_triangle(i, i + 1, i + 2);
        mesh.add_triangle(i + 1, i + 3, i + 2);
    }
    p.add(Shape::mesh(mesh));
}

fn arc(center: Pos2, radius: f32, from: f32, to: f32) -> Vec<Pos2> {
    let steps = 40;
    (0..=steps)
        .map(|i| {
            let a = from + (to - from) * i as f32 / steps as f32;
            pos2(center.x + radius * a.cos(), center.y + radius * a.sin())
        })
        .collect()
}

/// The vault dial around the padlock, `scale` 1 = 106 pt outer radius.
/// `speed` 1 = idle, higher while unlocking.
pub fn dial(p: &egui::Painter, center: Pos2, t: f32, speed: f32, scale: f32) {
    use std::f32::consts::{PI, TAU};
    // Tick marks on a slowly turning dial, every fifth one longer.
    let turn = t * 0.06 * speed;
    for i in 0..72 {
        let a = turn + i as f32 * TAU / 72.0;
        let long = i % 6 == 0;
        let (r0, r1) = if long { (84.0 * scale, 96.0 * scale) } else { (89.0 * scale, 95.0 * scale) };
        let alpha = if long { 150 } else { 70 };
        let dir = vec2(a.cos(), a.sin());
        p.line_segment([center + dir * r0, center + dir * r1], Stroke::new(if long { 2.0_f32 } else { 1.2_f32 }, Color32::from_rgba_unmultiplied(212, 167, 44, alpha)));
    }
    // Three gold arcs turning the other way.
    let spin = -t * 0.45 * speed;
    for k in 0..3 {
        let a = spin + k as f32 * TAU / 3.0;
        p.add(Shape::line(arc(center, 106.0 * scale, a, a + PI / 2.6), Stroke::new(3.0_f32, Color32::from_rgba_unmultiplied(242, 201, 76, 210))));
    }
    // A thin inner ring.
    p.circle_stroke(center, 76.0 * scale, Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(156, 122, 30, 160)));
    // A small marker running round the inner ring.
    let m = t * 0.9 * speed;
    p.circle_filled(center + vec2(m.cos(), m.sin()) * 76.0 * scale, 2.5, theme::GOLD_BRIGHT);
}

/// "Uni" in gold, "Safe" in ivory, centred on `pos`.
pub fn wordmark(p: &egui::Painter, pos: Pos2, size: f32) {
    let font = crate::text::semibold(size);
    let uni = p.layout_no_wrap("Uni".into(), font.clone(), theme::GOLD);
    let safe = p.layout_no_wrap("Safe".into(), font, theme::TEXT);
    let w = uni.size().x + safe.size().x;
    let x = pos.x - w / 2.0;
    let y = pos.y - uni.size().y / 2.0;
    let uw = uni.size().x;
    p.galley(pos2(x, y), uni, theme::GOLD);
    p.galley(pos2(x + uw, y), safe, theme::TEXT);
}

/// Small spaced-out capitals, like "E N T E R   P A S S W O R D".
pub fn caption(p: &egui::Painter, pos: Pos2, text: &str, color: Color32) {
    let spaced: String = text.chars().flat_map(|c| [c, '\u{2009}']).collect();
    p.text(pos, Align2::CENTER_CENTER, spaced, crate::text::regular(12.5), color);
}

/// The frame around the password field: dark, with a gold edge that glows
/// while the field has focus.
pub fn field_frame(p: &egui::Painter, rect: Rect, focused: bool) {
    if focused {
        for (grow, alpha) in [(6.0, 20u8), (3.0, 40)] {
            p.rect_stroke(rect.expand(grow), CornerRadius::same(12), Stroke::new(2.0_f32, Color32::from_rgba_unmultiplied(242, 201, 76, alpha)), StrokeKind::Outside);
        }
    }
    let line = if focused { theme::GOLD_BRIGHT } else { theme::GOLD_DEEP };
    p.rect(rect, CornerRadius::same(10), Color32::from_rgba_unmultiplied(3, 10, 8, 235), Stroke::new(1.2_f32, line), StrokeKind::Inside);
}

/// Sideways shake after a wrong password (offset in points).
pub fn shake(since: Option<std::time::Instant>) -> f32 {
    let Some(s) = since else { return 0.0 };
    let e = s.elapsed().as_secs_f32();
    if e > 0.45 {
        return 0.0;
    }
    (e * 55.0).sin() * 9.0 * (1.0 - e / 0.45)
}
