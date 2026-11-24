//! Small line icons drawn with the painter (designed on a 16×16 grid).

use eframe::egui::{pos2, Color32, Painter, Rect, Shape, Stroke, StrokeKind};

#[derive(Clone, Copy, PartialEq)]
pub enum Icon {
    Folder,
    File,
    Picture,
    Up,
    NewFolder,
    Export,
    Trash,
    Rename,
    List,
    Grid,
    Gear,
    Lock,
    Hourglass,
    Drive,
}

pub fn paint(p: &Painter, rect: Rect, icon: Icon, color: Color32) {
    let s = rect.height() / 16.0;
    let c = rect.center();
    let pt = |x: f32, y: f32| pos2(c.x + x * s, c.y + y * s);
    let line = Stroke::new(1.5 * s, color);
    match icon {
        Icon::Folder | Icon::NewFolder => {
            p.add(Shape::closed_line(
                vec![pt(-7.0, -5.0), pt(-2.5, -5.0), pt(-1.0, -3.5), pt(7.0, -3.5), pt(7.0, 6.0), pt(-7.0, 6.0)],
                line,
            ));
            if icon == Icon::NewFolder {
                p.line_segment([pt(0.0, -0.5), pt(0.0, 4.5)], line);
                p.line_segment([pt(-2.5, 2.0), pt(2.5, 2.0)], line);
            }
        }
        Icon::File | Icon::Picture => {
            p.add(Shape::closed_line(vec![pt(-5.0, -7.0), pt(2.0, -7.0), pt(5.5, -3.5), pt(5.5, 7.0), pt(-5.0, 7.0)], line));
            p.add(Shape::line(vec![pt(2.0, -7.0), pt(2.0, -3.5), pt(5.5, -3.5)], line));
            if icon == Icon::Picture {
                p.add(Shape::line(vec![pt(-3.5, 5.0), pt(-1.0, 1.5), pt(1.0, 3.5), pt(2.5, 2.0), pt(4.0, 5.0)], line));
                p.circle_filled(pt(-1.5, -2.0), 1.3 * s, color);
            }
        }
        Icon::Up => {
            p.line_segment([pt(0.0, 6.5), pt(0.0, -6.0)], line);
            p.add(Shape::line(vec![pt(-5.0, -1.0), pt(0.0, -6.0), pt(5.0, -1.0)], line));
        }
        Icon::Export => {
            p.line_segment([pt(0.0, 3.0), pt(0.0, -7.0)], line);
            p.add(Shape::line(vec![pt(-4.0, -3.0), pt(0.0, -7.0), pt(4.0, -3.0)], line));
            p.add(Shape::line(vec![pt(-6.5, 1.0), pt(-6.5, 6.5), pt(6.5, 6.5), pt(6.5, 1.0)], line));
        }
        Icon::Trash => {
            p.line_segment([pt(-6.5, -4.5), pt(6.5, -4.5)], line);
            p.add(Shape::line(vec![pt(-2.5, -4.5), pt(-2.0, -6.5), pt(2.0, -6.5), pt(2.5, -4.5)], line));
            p.add(Shape::line(vec![pt(-5.0, -4.5), pt(-4.0, 6.5), pt(4.0, 6.5), pt(5.0, -4.5)], line));
        }
        Icon::Rename => {
            p.add(Shape::closed_line(vec![pt(3.5, -6.5), pt(6.5, -3.5), pt(-3.0, 6.0), pt(-6.5, 6.5), pt(-6.0, 3.0)], line));
        }
        Icon::List => {
            for y in [-5.0, 0.0, 5.0] {
                p.circle_filled(pt(-6.0, y), 1.1 * s, color);
                p.line_segment([pt(-3.0, y), pt(7.0, y)], line);
            }
        }
        Icon::Grid => {
            for (x, y) in [(-6.5, -6.5), (0.5, -6.5), (-6.5, 0.5), (0.5, 0.5)] {
                p.rect_stroke(Rect::from_min_max(pt(x, y), pt(x + 6.0, y + 6.0)), 1.0, line, StrokeKind::Inside);
            }
        }
        Icon::Gear => {
            p.circle_stroke(c, 3.0 * s, line);
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::TAU / 8.0;
                p.line_segment([pt(5.0 * a.cos(), 5.0 * a.sin()), pt(7.0 * a.cos(), 7.0 * a.sin())], Stroke::new(2.0 * s, color));
            }
            p.circle_stroke(c, 5.0 * s, line);
        }
        Icon::Lock => {
            p.add(Shape::line(
                (0..=12).map(|i| {
                    let a = std::f32::consts::PI + std::f32::consts::PI * i as f32 / 12.0;
                    pt(4.0 * a.cos(), -2.0 + 4.0 * a.sin())
                })
                .chain([pt(4.0, -2.0)])
                .collect(),
                line,
            ));
            p.line_segment([pt(-4.0, -2.0), pt(-4.0, 0.0)], line);
            p.line_segment([pt(4.0, -2.0), pt(4.0, 0.0)], line);
            p.rect_filled(Rect::from_min_max(pt(-6.0, 0.0), pt(6.0, 7.0)), 1.5 * s, color);
        }
        Icon::Hourglass => {
            p.line_segment([pt(-5.0, -7.0), pt(5.0, -7.0)], line);
            p.line_segment([pt(-5.0, 7.0), pt(5.0, 7.0)], line);
            p.add(Shape::line(vec![pt(-4.0, -7.0), pt(-4.0, -4.0), pt(0.0, 0.0), pt(-4.0, 4.0), pt(-4.0, 7.0)], line));
            p.add(Shape::line(vec![pt(4.0, -7.0), pt(4.0, -4.0), pt(0.0, 0.0), pt(4.0, 4.0), pt(4.0, 7.0)], line));
            p.add(Shape::convex_polygon(vec![pt(-2.5, 5.5), pt(0.0, 2.5), pt(2.5, 5.5)], color, Stroke::NONE));
        }
        Icon::Drive => {
            p.rect_stroke(Rect::from_min_max(pt(-7.0, -3.0), pt(7.0, 4.0)), 1.5 * s, line, StrokeKind::Inside);
            p.circle_filled(pt(4.0, 0.5), 1.0 * s, color);
        }
    }
}
