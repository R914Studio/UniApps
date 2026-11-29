//! The sliding banner at the top of Movies and Series: a few titles, one at
//! a time. Drag it sideways, or use the arrows and dots at its bottom right,
//! to see the next one; it slides in from the side.

use crate::epg::now_secs;
use crate::theme;
use eframe::egui::{self, pos2, Color32, Rect, Sense, Shape, Stroke, Vec2};

/// Counts as new (in the banner and its badges) when added this recently.
pub const NEW_SECS: i64 = 7 * 86400;
/// Titles in a banner, at most.
const MAX_PAGES: usize = 10;
/// A banner shows at least this many titles (the newest) when few are new.
const MIN_PAGES: usize = 5;
/// How far a drag must go to change the page.
const DRAG_TO_TURN: f32 = 70.0;
const SLIDE_SECS: f64 = 0.28;

/// The banner's titles, as indexes into `times` (when each was added or
/// last changed): the picked one first, then those new this week (newest
/// first), topped up with the newest when fewer than five are new.
pub fn banner_items(picked: Option<usize>, times: &[i64]) -> Vec<usize> {
    let mut newest: Vec<usize> = (0..times.len()).collect();
    let k = MAX_PAGES.min(newest.len());
    if k > 0 {
        newest.select_nth_unstable_by_key(k - 1, |&i| std::cmp::Reverse(times[i]));
        newest.truncate(k);
        newest.sort_by_key(|&i| std::cmp::Reverse(times[i]));
    }
    let now = now_secs();
    let fresh = newest.iter().filter(|&&i| now - times[i] < NEW_SECS).count();
    newest.truncate(fresh.max(MIN_PAGES));
    if let Some(p) = picked {
        newest.retain(|&i| i != p);
        newest.insert(0, p);
    }
    newest.truncate(MAX_PAGES);
    newest
}

/// Turns the banner to `new`, sliding it in from the side it came from.
fn turn(ctx: &egui::Context, id: egui::Id, page: &mut usize, new: usize, from_right: bool) {
    if new == *page {
        return;
    }
    *page = new;
    let now = ctx.input(|i| i.time);
    ctx.data_mut(|d| d.insert_temp(id.with("slide"), (now, if from_right { 1.0_f32 } else { -1.0 })));
}

/// Starts a slide of something keyed by `id` (a new season's episodes, say).
pub fn start_slide(ctx: &egui::Context, id: egui::Id, from_right: bool) {
    let now = ctx.input(|i| i.time);
    ctx.data_mut(|d| d.insert_temp(id.with("slide"), (now, if from_right { 1.0_f32 } else { -1.0 })));
}

/// How far to the side (in points) the content is while it slides in.
pub fn slide_offset(ctx: &egui::Context, id: egui::Id, width: f32) -> f32 {
    let Some((t0, dir)) = ctx.data(|d| d.get_temp::<(f64, f32)>(id.with("slide"))) else { return 0.0 };
    let t = ((ctx.input(|i| i.time) - t0) / SLIDE_SECS) as f32;
    if t >= 1.0 {
        return 0.0;
    }
    ctx.request_repaint();
    let eased = 1.0 - (1.0 - t.max(0.0)).powi(3);
    dir * width * 0.3 * (1.0 - eased)
}

/// Sideways dragging over the banner. Call before drawing the banner, so
/// its buttons stay on top of the drag area.
pub fn drag(ui: &mut egui::Ui, rect: Rect, id: egui::Id, count: usize, page: &mut usize) {
    if count < 2 {
        return;
    }
    let resp = ui.interact(rect, id.with("drag"), Sense::drag());
    let key = id.with("dragged");
    if resp.dragged() {
        let dx = resp.drag_delta().x;
        ui.ctx().data_mut(|d| *d.get_temp_mut_or(key, 0.0_f32) += dx);
    }
    if resp.drag_stopped() {
        let total: f32 = ui.ctx().data_mut(|d| d.remove_temp(key)).unwrap_or(0.0);
        if total <= -DRAG_TO_TURN {
            turn(ui.ctx(), id, page, (*page + 1) % count, true);
        } else if total >= DRAG_TO_TURN {
            turn(ui.ctx(), id, page, (*page + count - 1) % count, false);
        }
    }
}

/// The arrows and page dots at the banner's bottom right.
pub fn controls(ui: &mut egui::Ui, rect: Rect, id: egui::Id, count: usize, page: &mut usize) {
    if count < 2 {
        return;
    }
    let arrow = 34.0;
    let dot_step = 14.0;
    let size = Vec2::new(arrow * 2.0 + dot_step * count as f32 + 6.0, 34.0);
    let pill = Rect::from_min_size(pos2(rect.right() - 18.0 - size.x, rect.bottom() - 18.0 - size.y), size);
    let p = ui.painter();
    p.rect_filled(pill, 17, Color32::from_black_alpha(170));

    let left = Rect::from_min_size(pill.min, Vec2::splat(arrow));
    let right = Rect::from_min_size(pos2(pill.right() - arrow, pill.top()), Vec2::splat(arrow));
    for (r, back) in [(left, true), (right, false)] {
        let resp = ui.interact(r, id.with(("arrow", back)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        let color = if resp.hovered() { theme::ACCENT } else { Color32::WHITE };
        chevron(ui.painter(), r.center(), back, color);
        if resp.clicked() {
            let new = if back { (*page + count - 1) % count } else { (*page + 1) % count };
            turn(ui.ctx(), id, page, new, !back);
        }
    }
    for k in 0..count {
        let c = pos2(left.right() + 3.0 + dot_step * (k as f32 + 0.5), pill.center().y);
        let r = Rect::from_center_size(c, Vec2::new(dot_step, size.y));
        let resp = ui.interact(r, id.with(("dot", k)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        let on = k == *page;
        let color = if on { theme::ACCENT } else if resp.hovered() { Color32::from_gray(220) } else { Color32::from_gray(140) };
        ui.painter().circle_filled(c, if on { 4.5 } else { 3.5 }, color);
        if resp.clicked() {
            let new = k;
            turn(ui.ctx(), id, page, new, new > *page);
        }
    }
}

fn chevron(p: &egui::Painter, c: egui::Pos2, back: bool, color: Color32) {
    let dx = if back { 3.0 } else { -3.0 };
    let pts = vec![pos2(c.x + dx, c.y - 6.0), pos2(c.x - dx, c.y), pos2(c.x + dx, c.y + 6.0)];
    p.add(Shape::line(pts, Stroke::new(2.2_f32, color)));
}

/// The banner's content area, shifted while it slides in and clipped to
/// the banner.
pub fn content_ui(ui: &mut egui::Ui, rect: Rect, id: egui::Id) -> (egui::Ui, Rect) {
    let off = slide_offset(ui.ctx(), id, rect.width());
    let mut c = super::child(ui, rect, egui::Layout::top_down(egui::Align::Min));
    c.set_clip_rect(rect.intersect(ui.clip_rect()));
    (c, rect.translate(Vec2::new(off, 0.0)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picked_comes_first_and_newest_fill_in() {
        let now = now_secs();
        // 0..8 added long ago, 8 and 9 this week.
        let mut times: Vec<i64> = (0..10).map(|i| now - 400 * 86400 + i * 86400).collect();
        times[8] = now - 3600;
        times[9] = now - 7200;
        let items = banner_items(None, &times);
        assert_eq!(items.len(), MIN_PAGES, "topped up to five");
        assert_eq!(&items[..2], &[8, 9], "new ones first, newest first");
        let items = banner_items(Some(2), &times);
        assert_eq!(items[0], 2, "picked one first");
        assert_eq!(items.iter().filter(|&&i| i == 2).count(), 1);
    }

    #[test]
    fn many_new_shows_ten() {
        let now = now_secs();
        let times: Vec<i64> = (0..30).map(|i| now - i * 60).collect();
        let items = banner_items(None, &times);
        assert_eq!(items.len(), MAX_PAGES);
        assert_eq!(items[0], 0);
    }

    #[test]
    fn empty() {
        assert!(banner_items(None, &[]).is_empty());
    }
}
