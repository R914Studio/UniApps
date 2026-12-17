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
    /// Picture settings: a circle, half filled (contrast).
    Contrast,
    /// Circular arrow turning back (rewind).
    Back,
    /// Circular arrow turning forward.
    Forward,
    Pencil,
    Trash,
    Plus,
    /// Three bars of an equalizer: "playing".
    Bars,
    /// Five-pointed star outline (not a favourite).
    Star,
    /// Filled star (a favourite).
    StarFilled,
    /// A dot with radio waves either side: the Live tab.
    Broadcast,
    /// A film strip: the Movies tab.
    Film,
    /// Stacked screens: the Series tab.
    Stack,
    /// Arrow pointing left: back.
    ArrowLeft,
    /// A grid of programme blocks: the TV guide.
    Guide,
    /// Rows: the channel list.
    List,
    /// Clock with a turning-back arrow: catch-up.
    Catchup,
    /// Play to the end then a bar: next episode.
    Next,
    /// A bar then play backwards: previous episode.
    Previous,
    /// Six dots: drag to reorder.
    Grip,
    /// Arrows up and down: sort.
    Sort,
    /// Arrow down onto a line: download, and the Downloads tab.
    Download,
    /// A check mark: downloaded.
    Check,
    /// A cross: cancel.
    Close,
    /// A cup on a stand: the Live Events tab.
    Trophy,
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
        Icon::Contrast => {
            painter.circle_stroke(c, 6.5 * s, thin);
            let half: Vec<_> = (0..=16)
                .map(|k| {
                    let a = -std::f32::consts::FRAC_PI_2 + std::f32::consts::PI * k as f32 / 16.0;
                    p(6.5 * a.cos(), 6.5 * a.sin())
                })
                .collect();
            painter.add(Shape::convex_polygon(half, color, Stroke::NONE));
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
        Icon::Star | Icon::StarFilled => {
            let points: Vec<Pos2> = (0..10)
                .map(|i| {
                    let r = if i % 2 == 0 { 7.5 } else { 3.2 };
                    let a = (-90.0 + 36.0 * i as f32).to_radians();
                    p(r * a.cos(), r * a.sin() + 0.6)
                })
                .collect();
            if let Icon::StarFilled = icon {
                // Not convex, so a fan of triangles from the centre.
                let centre = p(0.0, 0.6);
                for i in 0..10 {
                    painter.add(Shape::convex_polygon(vec![centre, points[i], points[(i + 1) % 10]], color, Stroke::NONE));
                }
            } else {
                painter.add(Shape::closed_line(points, thin));
            }
        }
        Icon::Broadcast => {
            painter.circle_filled(p(0.0, 0.0), 1.8 * s, color);
            for (radius, side) in [(4.0, 1.0), (7.0, 1.0), (4.0, -1.0), (7.0, -1.0)] {
                let (from, to) = if side > 0.0 { (-45.0, 45.0) } else { (135.0, 225.0) };
                painter.add(Shape::line(arc_deg(p(0.0, 0.0), radius * s, from, to), thin));
            }
        }
        Icon::Film => {
            let outer = Rect::from_min_max(p(-6.5, -6.5), p(6.5, 6.5));
            painter.rect_stroke(outer, 1.5 * s, thin, StrokeKind::Inside);
            for x in [-3.5, 3.5] {
                painter.line_segment([p(x, -6.5), p(x, 6.5)], thin);
            }
            for y in [-2.5, 2.5] {
                painter.line_segment([p(-6.5, y), p(-3.5, y)], thin);
                painter.line_segment([p(3.5, y), p(6.5, y)], thin);
            }
        }
        Icon::Stack => {
            let screen = Rect::from_min_max(p(-7.0, -2.5), p(7.0, 6.5));
            painter.rect_stroke(screen, 1.5 * s, thin, StrokeKind::Inside);
            painter.line_segment([p(-5.0, -5.0), p(5.0, -5.0)], thin);
            painter.line_segment([p(-3.0, -7.5), p(3.0, -7.5)], thin);
        }
        Icon::ArrowLeft => {
            painter.line_segment([p(-6.5, 0.0), p(6.5, 0.0)], thin);
            painter.add(Shape::line(vec![p(-1.0, -5.5), p(-6.5, 0.0), p(-1.0, 5.5)], thin));
        }
        Icon::Guide => {
            let outer = Rect::from_min_max(p(-7.0, -6.0), p(7.0, 6.0));
            painter.rect_stroke(outer, 1.5 * s, thin, StrokeKind::Inside);
            painter.line_segment([p(-7.0, -2.0), p(7.0, -2.0)], thin);
            painter.line_segment([p(-7.0, 2.0), p(7.0, 2.0)], thin);
            painter.line_segment([p(-2.0, -6.0), p(-2.0, -2.0)], thin);
            painter.line_segment([p(2.5, -2.0), p(2.5, 2.0)], thin);
            painter.line_segment([p(-0.5, 2.0), p(-0.5, 6.0)], thin);
        }
        Icon::List => {
            for y in [-5.0, 0.0, 5.0] {
                painter.circle_filled(p(-6.0, y), 1.2 * s, color);
                painter.line_segment([p(-3.0, y), p(7.0, y)], thin);
            }
        }
        Icon::Catchup => {
            painter.add(Shape::line(arc_deg(p(0.5, 0.5), 6.5 * s, -150.0, 160.0), thin));
            painter.add(Shape::line(vec![p(-6.5, -6.5), p(-5.2, -2.8), p(-1.5, -3.8)], thin));
            painter.add(Shape::line(vec![p(0.5, -3.0), p(0.5, 0.5), p(3.0, 2.5)], thin));
        }
        Icon::Next => {
            painter.add(Shape::convex_polygon(vec![p(-6.0, -6.0), p(3.0, 0.0), p(-6.0, 6.0)], color, Stroke::NONE));
            painter.rect_filled(Rect::from_min_max(p(4.0, -6.0), p(6.5, 6.0)), 1.0, color);
        }
        Icon::Previous => {
            painter.add(Shape::convex_polygon(vec![p(6.0, -6.0), p(6.0, 6.0), p(-3.0, 0.0)], color, Stroke::NONE));
            painter.rect_filled(Rect::from_min_max(p(-6.5, -6.0), p(-4.0, 6.0)), 1.0, color);
        }
        Icon::Grip => {
            for x in [-2.5, 2.5] {
                for y in [-5.0, 0.0, 5.0] {
                    painter.circle_filled(p(x, y), 1.4 * s, color);
                }
            }
        }
        Icon::Sort => {
            painter.add(Shape::line(vec![p(-6.0, -2.5), p(-3.0, -6.0), p(0.0, -2.5)], thin));
            painter.line_segment([p(-3.0, -6.0), p(-3.0, 6.0)], thin);
            painter.add(Shape::line(vec![p(0.5, 2.5), p(3.5, 6.0), p(6.5, 2.5)], thin));
            painter.line_segment([p(3.5, -6.0), p(3.5, 6.0)], thin);
        }
        Icon::Download => {
            painter.line_segment([p(0.0, -7.0), p(0.0, 3.0)], thin);
            painter.add(Shape::line(vec![p(-4.5, -1.5), p(0.0, 3.0), p(4.5, -1.5)], thin));
            painter.add(Shape::line(vec![p(-6.5, 3.5), p(-6.5, 6.5), p(6.5, 6.5), p(6.5, 3.5)], thin));
        }
        Icon::Check => {
            let thick = Stroke::new(2.0 * s, color);
            painter.add(Shape::line(vec![p(-6.0, 0.5), p(-2.0, 4.5), p(6.0, -4.5)], thick));
        }
        Icon::Close => {
            painter.line_segment([p(-5.0, -5.0), p(5.0, 5.0)], thin);
            painter.line_segment([p(5.0, -5.0), p(-5.0, 5.0)], thin);
        }
        Icon::Trophy => {
            // The cup, its handles, the stem and the base.
            let cup = vec![p(-5.0, -7.0), p(5.0, -7.0), p(4.5, -2.0), p(2.5, 0.5), p(-2.5, 0.5), p(-4.5, -2.0), p(-5.0, -7.0)];
            painter.add(Shape::line(cup, thin));
            painter.add(Shape::line(vec![p(-5.0, -5.5), p(-7.5, -5.5), p(-7.0, -2.5), p(-4.5, -1.5)], thin));
            painter.add(Shape::line(vec![p(5.0, -5.5), p(7.5, -5.5), p(7.0, -2.5), p(4.5, -1.5)], thin));
            painter.line_segment([p(0.0, 0.5), p(0.0, 4.0)], thin);
            painter.line_segment([p(-2.5, 4.0), p(2.5, 4.0)], thin);
            painter.line_segment([p(-4.0, 7.0), p(4.0, 7.0)], thin);
            painter.line_segment([p(-2.5, 4.0), p(-3.5, 7.0)], thin);
            painter.line_segment([p(2.5, 4.0), p(3.5, 7.0)], thin);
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
