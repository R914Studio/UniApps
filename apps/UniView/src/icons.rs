//! Button icons, drawn with vector shapes so they are crisp at any DPI.

use std::f32::consts::PI;

use eframe::egui::{Align2, Color32, FontId, Painter, Pos2, Shape, Stroke, pos2, vec2};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Prev,
    Next,
    Fit,
    Actual,
    Rotate,
    Adjust,
    Info,
    Slideshow,
    Delete,
    Fullscreen,
}

pub fn paint(p: &Painter, icon: Icon, c: Pos2, color: Color32) {
    let s = Stroke::new(2.0, color);
    let at = |x: f32, y: f32| c + vec2(x, y);
    match icon {
        Icon::Prev => {
            p.add(Shape::line(vec![at(3.5, -7.0), at(-3.5, 0.0), at(3.5, 7.0)], s));
        }
        Icon::Next => {
            p.add(Shape::line(vec![at(-3.5, -7.0), at(3.5, 0.0), at(-3.5, 7.0)], s));
        }
        Icon::Fit => {
            // a frame with four arrows pointing out of the centre
            for (dx, dy) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                let tip = at(8.0 * dx, 8.0 * dy);
                p.line_segment([at(2.5 * dx, 2.5 * dy), tip], s);
                p.add(Shape::line(vec![tip - vec2(4.5 * dx, 0.0), tip, tip - vec2(0.0, 4.5 * dy)], s));
            }
        }
        Icon::Actual => {
            p.text(c, Align2::CENTER_CENTER, "1:1", FontId::proportional(13.0), color);
        }
        Icon::Rotate => {
            let r = 7.0;
            let (a0, a1) = (-0.35 * PI, 1.25 * PI);
            let pts: Vec<Pos2> = (0..=24)
                .map(|i| {
                    let a = a0 + (a1 - a0) * i as f32 / 24.0;
                    c + vec2(a.cos(), a.sin()) * r
                })
                .collect();
            let end = *pts.first().unwrap();
            p.add(Shape::line(pts, s));
            // arrow head at the start of the arc, pointing clockwise
            p.add(Shape::convex_polygon(
                vec![end + vec2(-4.5, -3.0), end + vec2(3.5, -4.5), end + vec2(1.5, 3.5)],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Adjust => {
            p.circle_stroke(c, 8.0, s);
            let half: Vec<Pos2> = (0..=16)
                .map(|i| {
                    let a = PI / 2.0 + PI * i as f32 / 16.0;
                    c + vec2(a.cos(), a.sin()) * 8.0
                })
                .collect();
            p.add(Shape::convex_polygon(half, color, Stroke::NONE));
        }
        Icon::Info => {
            p.circle_stroke(c, 8.5, s);
            p.circle_filled(at(0.0, -4.0), 1.4, color);
            p.line_segment([at(0.0, -1.0), at(0.0, 4.5)], s);
        }
        Icon::Slideshow => {
            p.add(Shape::convex_polygon(
                vec![at(-5.0, -7.5), at(7.5, 0.0), at(-5.0, 7.5)],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Delete => {
            // trash can: lid, handle, body with two ribs
            p.line_segment([at(-8.0, -5.0), at(8.0, -5.0)], s);
            p.add(Shape::line(vec![at(-2.5, -5.0), at(-2.5, -8.0), at(2.5, -8.0), at(2.5, -5.0)], s));
            p.add(Shape::closed_line(vec![at(-6.0, -5.0), at(-5.0, 8.0), at(5.0, 8.0), at(6.0, -5.0)], s));
            p.line_segment([at(-2.0, -1.5), at(-1.7, 5.0)], Stroke::new(1.5, color));
            p.line_segment([at(2.0, -1.5), at(1.7, 5.0)], Stroke::new(1.5, color));
        }
        Icon::Fullscreen => {
            let (o, l) = (8.0, 5.0);
            for (dx, dy) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                let corner = at(o * dx, o * dy);
                p.add(Shape::line(
                    vec![corner - vec2(0.0, l * dy), corner, corner - vec2(l * dx, 0.0)],
                    s,
                ));
            }
        }
    }
}

/// Large faint chevron shown when hovering the left/right click zones.
pub fn edge_chevron(p: &Painter, c: Pos2, left: bool, color: Color32) {
    let d = if left { 1.0 } else { -1.0 };
    p.add(Shape::line(
        vec![pos2(c.x + 9.0 * d, c.y - 18.0), pos2(c.x - 9.0 * d, c.y), pos2(c.x + 9.0 * d, c.y + 18.0)],
        Stroke::new(3.0, color),
    ));
}

