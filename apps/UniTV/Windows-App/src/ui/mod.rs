//! The five tabs and the player, drawn into the main window.

pub mod downloads;
pub mod events;
pub mod banner;
pub mod guide;
pub mod live;
pub mod movies;
pub mod player;
pub mod quick;
pub mod series;

use crate::{text, theme, App, Tab, VideoSpot};
use chrono::{Local, TimeZone};
use eframe::egui::{self, pos2, Align2, FontId, Rect, Vec2};

/// Gap between the main blocks of a page.
pub const GAP: f32 = 20.0;

impl App {
    /// The area under the header. Returns where the video goes, if the
    /// current page shows it.
    pub(crate) fn main_view(&mut self, ctx: &egui::Context) -> Option<VideoSpot> {
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(theme::BG).inner_margin(egui::Margin { left: 24, right: 24, top: 22, bottom: 18 }))
            .show(ctx, |ui| {
                if self.catalog.is_none() && !matches!(self.tab, Tab::Quick | Tab::Downloads) && !self.player_view {
                    let msg = if self.fetch_rx.is_some() { "Loading your lists…" } else { "Connect in Settings to see your lists." };
                    if self.fetch_rx.is_some() {
                        let r = Rect::from_center_size(ui.max_rect().center() - Vec2::new(0.0, 30.0), Vec2::splat(28.0));
                        ui.put(r, egui::Spinner::new().size(28.0));
                    }
                    message(ui, ui.max_rect(), msg);
                    return None;
                }
                if self.player_view {
                    return self.player_page(ui, ctx);
                }
                match self.tab {
                    Tab::Quick => self.quick_page(ui, ctx),
                    Tab::Live => self.live_page(ui, ctx),
                    Tab::Movies => self.movies_page(ui),
                    Tab::Series => self.series_page(ui),
                    Tab::Events => {
                        self.events_page(ui);
                        None
                    }
                    Tab::Downloads => {
                        self.downloads_page(ui);
                        None
                    }
                }
            })
            .inner
    }
}

/// Grey text in the middle of `rect`.
pub fn message(ui: &egui::Ui, rect: Rect, text: &str) {
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, text, FontId::proportional(18.0), theme::MUTED);
}

/// A child Ui laid out inside `rect` (so it doesn't move the parent's cursor).
pub fn child(ui: &mut egui::Ui, rect: Rect, layout: egui::Layout) -> egui::Ui {
    ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(layout))
}

/// Local time of a Unix timestamp: "19:42".
pub fn clock(t: i64) -> String {
    Local.timestamp_opt(t, 0).single().map_or(String::new(), |d| d.format("%H:%M").to_string())
}

/// "Today", "Yesterday", or "Mon 17".
pub fn day_label(t: i64) -> String {
    let Some(d) = Local.timestamp_opt(t, 0).single() else { return String::new() };
    let today = Local::now().date_naive();
    match (today - d.date_naive()).num_days() {
        0 => "Today".into(),
        1 => "Yesterday".into(),
        -1 => "Tomorrow".into(),
        _ => d.format("%a %d").to_string(),
    }
}

/// "m:ss" or "h:mm:ss".
pub fn format_duration(secs: f64) -> String {
    let t = secs.max(0.0).round() as u64;
    let (h, m, s) = (t / 3600, t / 60 % 60, t % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

/// "1h 10m" or "42 min".
pub fn format_minutes(secs: f64) -> String {
    let m = (secs.max(0.0) / 60.0).round() as u64;
    if m >= 60 {
        format!("{}h {:02}m", m / 60, m % 60)
    } else {
        format!("{m} min")
    }
}

/// Up to two letters for a channel tile: "MBC 1" -> "M1", "Al Jazeera" -> "AJ".
pub fn initials(name: &str) -> String {
    let out: String = name.split_whitespace().filter_map(|w| w.chars().find(|c| c.is_alphanumeric())).take(2).collect();
    out.to_uppercase()
}

/// The ✕ in the top right corner of a Continue watching tile (call before
/// drawing the tile, paint with `paint_remove_button` after).
pub fn remove_button(ui: &mut egui::Ui, tile: Rect, id: egui::Id) -> egui::Response {
    let r = Rect::from_center_size(pos2(tile.right() - 20.0, tile.top() + 20.0), Vec2::splat(28.0));
    ui.interact(r, id, egui::Sense::click()).on_hover_text("Remove from Continue watching").on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub fn paint_remove_button(ui: &egui::Ui, tile: Rect, resp: &egui::Response) {
    let c = pos2(tile.right() - 20.0, tile.top() + 20.0);
    let fill = if resp.hovered() { theme::LIVE } else { egui::Color32::from_black_alpha(200) };
    ui.painter().circle_filled(c, 13.0, fill);
    crate::icons::paint(ui.painter(), Rect::from_center_size(c, Vec2::splat(11.0)), crate::icons::Icon::Close, egui::Color32::WHITE);
}

/// A section title with an optional count pill after it; returns the rect used.
pub fn section_title(ui: &egui::Ui, pos: egui::Pos2, title: &str, count: Option<usize>) -> Rect {
    let painter = ui.painter();
    let galley = painter.layout_no_wrap(text::display(title).into_owned(), text::bold(19.0), theme::TEXT);
    let size = galley.size();
    painter.galley(pos, galley, theme::TEXT);
    let mut right = pos.x + size.x;
    if let Some(n) = count {
        let g = painter.layout_no_wrap(crate::xtream::group(n), text::semibold(12.0), theme::MUTED);
        let pill = Rect::from_min_size(pos2(right + 12.0, pos.y + size.y / 2.0 - 11.0), Vec2::new(g.size().x + 18.0, 22.0));
        painter.rect_filled(pill, 11, theme::RAISED);
        painter.galley(pill.center() - g.size() / 2.0, g, theme::MUTED);
        right = pill.right();
    }
    Rect::from_min_max(pos, pos2(right, pos.y + size.y))
}

#[cfg(test)]
mod tests {
    #[test]
    fn initials() {
        assert_eq!(super::initials("MBC 1"), "M1");
        assert_eq!(super::initials("Al Jazeera"), "AJ");
        assert_eq!(super::initials("A&E"), "A");
        assert_eq!(super::initials("OXYGEN"), "O");
        assert_eq!(super::initials("ID +1"), "I1");
    }
}
