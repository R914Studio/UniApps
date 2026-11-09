//! Small vector icons drawn with the egui painter, so they don't depend on
//! which symbols the fonts happen to contain.

use eframe::egui::{self, pos2, Color32, Painter, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Vec2};

#[derive(Clone, Copy)]
pub enum Icon {
    Speaker,
    SpeakerMuted,
    Play,
    Pause,
    Stop,
    Pip,
    Pin,
    Fullscreen,
    /// Leave picture-in-picture (back to the full window).
    ExitPip,
    Search,
    Reload,
    /// Settings: three slider lines with knobs.
    Sliders,
    /// Circular arrow turning back (rewind).
    Back,
    /// Circular arrow turning forward.
    Forward,
    Pencil,
    Trash,
    Plus,
    /// Three bars of an equalizer: "playing".
    Bars,
}

/// A frameless button showing `icon`; highlights on hover like other buttons.
/// An empty `tooltip` shows none (for callers that draw their own).
pub fn button(ui: &mut egui::Ui, icon: Icon, tooltip: &str) -> egui::Response {
    icon_button(ui, icon, false, tooltip)
}

/// Like `button`, but drawn highlighted while `on` (for on/off settings).
pub fn toggle_button(ui: &mut egui::Ui, icon: Icon, on: bool, tooltip: &str) -> egui::Response {
    icon_button(ui, icon, on, tooltip)
}

fn icon_button(ui: &mut egui::Ui, icon: Icon, selected: bool, tooltip: &str) -> egui::Response {
    let side = ui.spacing().interact_size.y + 4.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(side + 4.0, side), Sense::click());
    if ui.is_rect_visible(rect) {
        let visuals = ui.style().interact_selectable(&resp, selected);
        if selected || resp.hovered() || resp.is_pointer_button_down_on() {
            ui.painter().rect_filled(rect, visuals.corner_radius, visuals.bg_fill);
        }
        let icon_rect = Rect::from_center_size(rect.center(), Vec2::splat(side * 0.75));
        paint(ui.painter(), icon_rect, icon, visuals.fg_stroke.color);
    }
    if tooltip.is_empty() {
        resp
    } else {
        resp.on_hover_text(tooltip)
    }
}

/// Draws `icon` inside `rect` (designed on a 16x16 grid centred on 0,0).
pub fn paint(painter: &Painter, rect: Rect, icon: Icon, color: Color32) {
    let s = rect.height() / 16.0;
    let c = rect.center();
    let p = |x: f32, y: f32| pos2(c.x + x * s, c.y + y * s);
    let thin = Stroke::new(1.5 * s, color);
    match icon {
        Icon::Speaker | Icon::SpeakerMuted => {
            let left = -6.0;
            painter.rect_filled(Rect::from_min_max(p(left, -2.5), p(-2.5, 2.5)), 0.0, color);
            painter.add(Shape::convex_polygon(
                vec![p(-3.0, -2.5), p(1.5, -6.5), p(1.5, 6.5), p(-3.0, 2.5)],
                color,
                Stroke::NONE,
            ));
            if let Icon::Speaker = icon {
                for radius in [3.5, 6.5] {
                    painter.add(Shape::line(arc(p(1.5, 0.0), radius * s, 50.0), thin));
                }
            } else {
                let slash = Stroke::new(2.0 * s, Color32::from_rgb(235, 85, 85));
                painter.line_segment([p(-7.5, -7.5), p(7.5, 7.5)], slash);
            }
        }
        Icon::Play => {
            painter.add(Shape::convex_polygon(
                vec![p(-4.5, -6.5), p(6.5, 0.0), p(-4.5, 6.5)],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Stop => {
            painter.rect_filled(Rect::from_min_max(p(-5.5, -5.5), p(5.5, 5.5)), 1.5, color);
        }
        Icon::Pip => {
            let outer = Rect::from_min_max(p(-7.0, -5.5), p(7.0, 5.5));
            painter.rect_stroke(outer, 1.5, thin, StrokeKind::Inside);
            painter.rect_filled(Rect::from_min_max(p(0.5, 0.5), p(5.5, 4.0)), 1.0, color);
        }
        Icon::Pin => {
            // Upright push pin in outline: cap, body flaring to a base, needle.
            // Drawn at 75% so it doesn't look heavier than its neighbours.
            let q = |x: f32, y: f32| p(x * 0.75, y * 0.75);
            painter.add(Shape::closed_line(
                vec![
                    q(-3.5, -7.0),
                    q(3.5, -7.0),
                    q(3.5, -5.5),
                    q(2.5, -5.5),
                    q(2.5, -1.5),
                    q(5.5, 1.5),
                    q(5.5, 3.0),
                    q(-5.5, 3.0),
                    q(-5.5, 1.5),
                    q(-2.5, -1.5),
                    q(-2.5, -5.5),
                    q(-3.5, -5.5),
                ],
                thin,
            ));
            painter.line_segment([q(0.0, 3.0), q(0.0, 7.5)], thin);
        }
        Icon::Fullscreen => {
            // Four corner brackets.
            for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                let corner = p(6.5 * x, 5.5 * y);
                painter.add(Shape::line(
                    vec![p(6.5 * x, 5.5 * y - 4.0 * y), corner, p(6.5 * x - 4.5 * x, 5.5 * y)],
                    thin,
                ));
            }
        }
        Icon::ExitPip => {
            // Window outline with an arrow pointing out of it.
            let outer = Rect::from_min_max(p(-7.0, -5.5), p(7.0, 5.5));
            painter.rect_stroke(outer, 1.5, thin, StrokeKind::Inside);
            painter.line_segment([p(-3.0, 2.5), p(3.0, -2.5)], thin);
            painter.add(Shape::line(vec![p(-0.5, -2.5), p(3.0, -2.5), p(3.0, 1.0)], thin));
        }
        Icon::Pause => {
            for x in [-5.0, 1.5] {
                painter.rect_filled(Rect::from_min_max(p(x, -6.0), p(x + 3.5, 6.0)), 1.0, color);
            }
        }
        Icon::Search => {
            painter.circle_stroke(p(-1.0, -1.0), 5.0 * s, thin);
            painter.line_segment([p(2.8, 2.8), p(6.5, 6.5)], thin);
        }
        Icon::Reload | Icon::Forward => {
            // Open circle ending top right, with an arrow head there.
            painter.add(Shape::line(arc_deg(p(0.0, 0.0), 6.0 * s, -40.0, 270.0), thin));
            painter.add(Shape::line(vec![p(6.0, -7.0), p(6.0, -2.5), p(1.5, -2.5)], thin));
        }
        Icon::Back => {
            painter.add(Shape::line(arc_deg(p(0.0, 0.0), 6.0 * s, -90.0, 220.0), thin));
            painter.add(Shape::line(vec![p(-6.0, -7.0), p(-6.0, -2.5), p(-1.5, -2.5)], thin));
        }
        Icon::Sliders => {
            for (y, knob) in [(-5.0, 3.0), (0.0, -2.5), (5.0, 4.5)] {
                painter.line_segment([p(-7.0, y), p(7.0, y)], thin);
                painter.circle_filled(p(knob, y), 2.0 * s, color);
            }
        }
        Icon::Pencil => {
            painter.add(Shape::closed_line(
                vec![p(3.5, -6.5), p(6.5, -3.5), p(-3.0, 6.0), p(-6.5, 6.5), p(-6.0, 3.0)],
                thin,
            ));
            painter.line_segment([p(1.5, -4.5), p(4.5, -1.5)], thin);
        }
        Icon::Trash => {
            painter.line_segment([p(-6.5, -4.5), p(6.5, -4.5)], thin);
            painter.add(Shape::line(vec![p(-2.5, -4.5), p(-2.0, -6.5), p(2.0, -6.5), p(2.5, -4.5)], thin));
            painter.add(Shape::line(vec![p(-5.0, -4.5), p(-4.0, 6.5), p(4.0, 6.5), p(5.0, -4.5)], thin));
            for x in [-1.5, 1.5] {
                painter.line_segment([p(x, -1.5), p(x, 3.5)], thin);
            }
        }
        Icon::Plus => {
            let thick = Stroke::new(1.8 * s, color);
            painter.line_segment([p(-6.0, 0.0), p(6.0, 0.0)], thick);
            painter.line_segment([p(0.0, -6.0), p(0.0, 6.0)], thick);
        }
        Icon::Bars => {
            for (x, top) in [(-6.5, -1.5), (-1.5, -6.5), (3.5, 0.5)] {
                painter.rect_filled(Rect::from_min_max(p(x, top), p(x + 3.0, 7.0)), 1.0 * s, color);
            }
        }
    }
}

/// Points of an arc from `from` to `to` degrees (0 = right, clockwise on screen).
fn arc_deg(center: Pos2, radius: f32, from: f32, to: f32) -> Vec<Pos2> {
    const STEPS: usize = 24;
    (0..=STEPS)
        .map(|i| {
            let rad = (from + (to - from) * i as f32 / STEPS as f32).to_radians();
            pos2(center.x + radius * rad.cos(), center.y + radius * rad.sin())
        })
        .collect()
}

/// Points of an arc opening to the right, spanning ±`half_angle` degrees.
fn arc(center: Pos2, radius: f32, half_angle: f32) -> Vec<Pos2> {
    const STEPS: usize = 12;
    (0..=STEPS)
        .map(|i| {
            let deg = -half_angle + 2.0 * half_angle * i as f32 / STEPS as f32;
            let rad = deg.to_radians();
            pos2(center.x + radius * rad.cos(), center.y + radius * rad.sin())
        })
        .collect()
}
