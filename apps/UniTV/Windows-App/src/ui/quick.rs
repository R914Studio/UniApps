//! Quick Access, laid out like the Live tab: the favourite channels as a list
//! on the left (logo and name on one line), the player on the right, and
//! what's on now under it. "Edit order" lets rows be dragged, edited,
//! removed and added.

use super::{child, clock, initials, section_title, GAP};
use crate::epg::now_secs;
use crate::icons::{self, Icon};
use crate::theme::{self, Kind};
use crate::xtream::LiveStream;
use crate::{text, App, VideoSpot};
use eframe::egui::{self, pos2, Align, Align2, Layout, Rect, Sense, Stroke, StrokeKind, Vec2};

/// Width of the channel list (it gives up some room on narrow windows).
const LIST_WIDTH: f32 = 320.0;
const MIN_LIST: f32 = 240.0;
const ROW_HEIGHT: f32 = 52.0;
const LOGO: f32 = 36.0;
const HEADER_HEIGHT: f32 = 52.0;
/// Room under the player for what's on now.
const INFO_HEIGHT: f32 = 92.0;

enum RowAction {
    Play(usize),
    Edit(usize),
    Remove(usize),
    /// Move the row at the first index to the second.
    Move(usize, usize),
}

impl App {
    pub(crate) fn quick_page(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) -> Option<VideoSpot> {
        let full = ui.available_rect_before_wrap();
        let list_w = LIST_WIDTH.min(full.width() * 0.34).max(MIN_LIST);
        let list = Rect::from_min_size(full.min, Vec2::new(list_w, full.height()));

        // The player takes the rest, as big as fits with what's on now under it.
        let right = Rect::from_min_max(pos2(list.right() + GAP, full.top()), full.max);
        let controls_h = self.controls_height();
        let video_h = (right.width() * 9.0 / 16.0).min(right.height() - controls_h - INFO_HEIGHT - GAP).max(120.0);
        let card = Rect::from_min_size(right.min, Vec2::new(right.width(), video_h + controls_h));
        let spot = self.player_card(ui, ctx, card, "Pick a channel on the left");
        let info = Rect::from_min_max(pos2(right.left(), card.bottom() + GAP), right.max);
        self.quick_now_on(ui, info);

        self.quick_list(ui, list);
        Some(spot)
    }

    /// Quick Access entries matching the search box, in order.
    fn shown_quick(&self) -> Vec<usize> {
        let needle = self.search[crate::Tab::Quick as usize].trim().to_lowercase();
        (0..self.cfg.channels.len())
            .filter(|&i| needle.is_empty() || self.cfg.channels[i].name.to_lowercase().contains(&needle))
            .collect()
    }

    /// The provider's channel behind Quick Access entry `idx`, if any.
    fn quick_stream(&self, idx: usize) -> Option<LiveStream> {
        let ch = self.cfg.channels.get(idx)?;
        if !ch.custom_url.trim().is_empty() {
            return None;
        }
        self.catalog.as_ref()?.live(ch.stream_id.trim()).cloned()
    }

    /// Under the player: the channel playing, what's on now (with how far
    /// in) and what's next.
    fn quick_now_on(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let Some(idx) = self.quick_playing() else { return };
        let name = self.cfg.channels[idx].name.clone();
        let p = ui.painter().clone();
        let stream = self.quick_stream(idx);
        let logo = Rect::from_min_size(rect.min + Vec2::new(0.0, 4.0), Vec2::splat(56.0));
        match &stream {
            Some(s) => self.channel_logo(&p, logo, s),
            None => initials_tile(&p, logo, &name),
        }
        let x = logo.right() + 16.0;
        let w = (rect.right() - x).max(60.0);
        let title = theme::fit_text(&p, &name, text::bold(18.0), theme::TEXT, w, 1);
        p.galley(pos2(x, rect.top() + 2.0), title, theme::TEXT);

        let progs = stream
            .as_ref()
            .and_then(|s| Some(self.guide.as_ref()?.programmes(&s.epg_id).to_vec()))
            .unwrap_or_default();
        let now = now_secs();
        let Some(i) = progs.iter().position(|pr| pr.start <= now && now < pr.stop) else {
            let msg = if stream.is_some() { "No programme info" } else { "Your own stream" };
            p.text(pos2(x, rect.top() + 34.0), Align2::LEFT_TOP, msg, text::regular(13.0), theme::MUTED);
            return;
        };
        let cur = &progs[i];
        let when = format!("{} – {}", clock(cur.start), clock(cur.stop));
        let wg = p.layout_no_wrap(when, text::regular(13.0), theme::MUTED);
        let ww = wg.size().x;
        p.galley(pos2(x, rect.top() + 34.0), wg, theme::MUTED);
        let pt = theme::fit_text(&p, &cur.title, text::semibold(14.0), theme::TEXT, (w - ww - 14.0).max(40.0), 1);
        p.galley(pos2(x + ww + 14.0, rect.top() + 33.0), pt, theme::TEXT);
        let span = (cur.stop - cur.start).max(1) as f32;
        let bar = Rect::from_min_size(pos2(x, rect.top() + 58.0), Vec2::new(w.min(420.0), 3.0));
        theme::progress_bar(&p, bar, (now - cur.start) as f32 / span);
        if let Some(next) = progs.get(i + 1) {
            let text = format!("Next  {}  {}", clock(next.start), next.title);
            let ng = theme::fit_text(&p, &text, text::regular(12.0), theme::MUTED, w, 1);
            p.galley(pos2(x, rect.top() + 68.0), ng, theme::MUTED);
        }
    }

    fn quick_list(&mut self, ui: &mut egui::Ui, rect: Rect) {
        ui.painter().rect(rect, 14, theme::CARD, Stroke::new(1.0_f32, theme::LINE), StrokeKind::Inside);

        // Title, count and Edit order
        let header = Rect::from_min_size(rect.min, Vec2::new(rect.width(), HEADER_HEIGHT)).shrink2(Vec2::new(16.0, 0.0));
        let shown = self.shown_quick();
        section_title(ui, pos2(header.left(), header.center().y - 13.0), "Quick Access", Some(shown.len()));
        let mut right = child(ui, header, Layout::right_to_left(Align::Center));
        let label = if self.quick.editing { "Done" } else { "Edit order" };
        if theme::button(&mut right, Kind::Outline, None, label, None, 34.0, true).clicked() {
            self.quick.editing = !self.quick.editing;
            self.quick.dragging = None;
        }
        ui.painter().hline(rect.x_range(), rect.top() + HEADER_HEIGHT, Stroke::new(1.0_f32, theme::LINE));

        let body = Rect::from_min_max(pos2(rect.left() + 1.0, rect.top() + HEADER_HEIGHT + 1.0), pos2(rect.right() - 1.0, rect.bottom() - 8.0));
        if self.cfg.channels.is_empty() && !self.quick.editing {
            let galley = ui.painter().layout(
                "Add channels with the ☆ in the Live tab, or press Edit order to add your own.".into(),
                text::regular(14.0),
                theme::MUTED,
                body.width() - 40.0,
            );
            ui.painter().galley(body.center() - galley.size() / 2.0, galley, theme::MUTED);
            return;
        }

        let editing = self.quick.editing;
        let mut action = None;
        let mut rows: Vec<(usize, Rect)> = Vec::new();
        let mut list_ui = child(ui, body, Layout::top_down(Align::Min));
        egui::ScrollArea::vertical().id_salt("quick_list").auto_shrink([false, false]).show(&mut list_ui, |ui| {
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            for (n, &idx) in shown.iter().enumerate() {
                let last = n + 1 == shown.len() && !editing;
                let (r, a) = self.quick_row(ui, idx, last);
                rows.push((idx, r));
                if a.is_some() {
                    action = a;
                }
            }
            if editing && add_row(ui) {
                self.open_editor(None);
            }
        });
        self.quick.scroll_to_cursor = false;
        self.take_quick_drag(&ui.ctx().clone());

        // Dragging (by a row's grip, or a whole row in Edit order): show where
        // the row would land; drop it there.
        if let Some(from) = self.quick.dragging {
            let pointer = ui.ctx().pointer_latest_pos();
            let target = pointer.and_then(|p| rows.iter().find(|(_, r)| r.contains(p)).map(|(i, r)| (*i, *r)));
            if let Some((to, r)) = target.filter(|(to, _)| *to != from) {
                let y = if to > from { r.bottom() } else { r.top() };
                ui.painter().hline(r.x_range(), y, Stroke::new(2.0_f32, theme::ACCENT));
                if ui.ctx().input(|i| i.pointer.any_released()) {
                    action = Some(RowAction::Move(from, to));
                }
            }
            if ui.ctx().input(|i| i.pointer.any_released()) {
                self.quick.dragging = None;
            }
        }

        match action {
            Some(RowAction::Play(i)) => self.play_channel(i),
            Some(RowAction::Edit(i)) => self.open_editor(Some(i)),
            Some(RowAction::Remove(i)) => self.remove_channel(i),
            Some(RowAction::Move(from, to)) => {
                let ch = self.cfg.channels.remove(from);
                self.cfg.channels.insert(to, ch);
                self.quick.cursor = None;
                self.save_config();
            }
            None => {}
        }
    }

    /// One row: logo and name on one line, the playing marker. In Edit order
    /// it can be dragged and has edit / remove buttons.
    fn quick_row(&mut self, ui: &mut egui::Ui, idx: usize, last: bool) -> (Rect, Option<RowAction>) {
        let editing = self.quick.editing;
        let sense = if editing { Sense::click_and_drag() } else { Sense::click() };
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), ROW_HEIGHT), sense);
        let cursor = if editing { egui::CursorIcon::Grab } else { egui::CursorIcon::PointingHand };
        let resp = resp.on_hover_cursor(cursor);
        let hovered = ui.rect_contains_pointer(rect);
        let playing = self.quick_playing() == Some(idx);
        if self.quick.cursor == Some(idx) && self.quick.scroll_to_cursor {
            resp.scroll_to_me(None);
        }
        let dragged = self.quick.dragging == Some(idx);
        let p = ui.painter().clone();
        if playing {
            p.rect_filled(rect, 0, theme::ACCENT_SOFT);
            p.rect_filled(Rect::from_min_size(rect.min, Vec2::new(3.0, rect.height())), 0, theme::ACCENT);
        } else if hovered {
            p.rect_filled(rect, 0, theme::RAISED);
        }
        if !last {
            p.hline(rect.x_range(), rect.bottom() - 0.5, Stroke::new(1.0_f32, theme::LINE));
        }
        let cy = rect.center().y;
        let mut x = rect.left() + 14.0;
        // The grip: drag it to move the channel (any time, as in the Live
        // tab's categories).
        let handle = Rect::from_min_size(rect.min, Vec2::new(36.0, ROW_HEIGHT));
        let grip = ui.interact(handle, ui.id().with(("quick_grip", idx)), Sense::drag());
        let grip_color = if grip.hovered() || dragged { theme::TEXT } else { theme::DISABLED };
        icons::paint(&p, Rect::from_center_size(pos2(x + 6.0, cy), Vec2::splat(12.0)), Icon::Grip, grip_color);
        if grip.drag_started() {
            ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("quick_drag"), idx));
        }
        grip.on_hover_cursor(egui::CursorIcon::Grab).on_hover_text("Drag to move");
        x += 22.0;
        let logo = Rect::from_min_size(pos2(x, cy - LOGO / 2.0), Vec2::splat(LOGO));
        let name = self.cfg.channels[idx].name.clone();
        match self.quick_stream(idx) {
            Some(s) => self.channel_logo(&p, logo, &s),
            None => initials_tile(&p, logo, &name),
        }

        let right_room = if editing { 66.0 } else if playing { 34.0 } else { 14.0 };
        let name_x = logo.right() + 12.0;
        let name_w = (rect.right() - right_room - name_x).max(30.0);
        let alpha = if dragged { 0.4 } else { 1.0 };
        let color = if playing { theme::TEXT } else { theme::TEXT.gamma_multiply(0.92 * alpha) };
        let g = theme::fit_text(&p, &name, text::semibold(14.0), color, name_w, 1);
        p.galley(pos2(name_x, cy - g.size().y / 2.0), g, color);

        let mut action = None;
        if editing {
            if resp.drag_started() {
                // The list notes it via memory (see `take_quick_drag`).
                ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("quick_drag"), idx));
            }
            let corner = Rect::from_min_max(pos2(rect.right() - 66.0, cy - 13.0), pos2(rect.right() - 8.0, cy + 13.0));
            let mut buttons = child(ui, corner, Layout::right_to_left(Align::Center));
            buttons.spacing_mut().item_spacing.x = 2.0;
            if theme::button(&mut buttons, Kind::Ghost, Some(Icon::Trash), "", None, 26.0, true).on_hover_text("Remove").clicked() {
                action = Some(RowAction::Remove(idx));
            }
            if theme::button(&mut buttons, Kind::Ghost, Some(Icon::Pencil), "", None, 26.0, true).on_hover_text("Edit").clicked() {
                action = Some(RowAction::Edit(idx));
            }
        } else {
            if playing {
                icons::paint(&p, Rect::from_center_size(pos2(rect.right() - 20.0, cy), Vec2::splat(12.0)), Icon::Bars, theme::ACCENT);
            }
            if resp.clicked() {
                action = Some(RowAction::Play(idx));
            }
        }
        let resp = if editing { resp } else { resp.on_hover_text(&name) };
        resp.context_menu(|ui| {
            if ui.button("Play").clicked() {
                action = Some(RowAction::Play(idx));
                ui.close_menu();
            }
            if ui.button("Edit").clicked() {
                action = Some(RowAction::Edit(idx));
                ui.close_menu();
            }
            ui.separator();
            if ui.add_enabled(idx > 0, egui::Button::new("Move up")).clicked() {
                action = Some(RowAction::Move(idx, idx - 1));
                ui.close_menu();
            }
            let last = idx + 1 >= self.cfg.channels.len();
            if ui.add_enabled(!last, egui::Button::new("Move down")).clicked() {
                action = Some(RowAction::Move(idx, idx + 1));
                ui.close_menu();
            }
            ui.separator();
            if ui.button("Remove from Quick Access").clicked() {
                action = Some(RowAction::Remove(idx));
                ui.close_menu();
            }
        });
        (rect, action)
    }

    /// Play the channel `step` rows away (arrow keys) among the shown ones.
    pub(crate) fn move_quick_cursor(&mut self, step: isize) {
        let shown = self.shown_quick();
        if shown.is_empty() {
            return;
        }
        let from = self.quick.cursor.or(self.quick_playing()).and_then(|c| shown.iter().position(|&i| i == c));
        let to = match from {
            None => 0,
            Some(p) => (p as isize + step).clamp(0, shown.len() as isize - 1) as usize,
        };
        // Remembered even if it fails to play, so the next arrow moves on from it.
        self.quick.cursor = Some(shown[to]);
        self.quick.scroll_to_cursor = true;
        if self.quick_playing() != Some(shown[to]) {
            self.play_channel(shown[to]);
        }
    }

    /// Picks up a drag started on a row this frame (see `quick_row`).
    fn take_quick_drag(&mut self, ctx: &egui::Context) {
        if let Some(idx) = ctx.data_mut(|d| d.remove_temp::<usize>(egui::Id::new("quick_drag"))) {
            self.quick.dragging = Some(idx);
        }
    }
}

/// A tinted tile with a channel's initials (own streams, or no list loaded).
fn initials_tile(p: &egui::Painter, rect: Rect, name: &str) {
    p.rect_filled(rect, 8, theme::placeholder(name));
    let font = text::bold(if rect.width() > 48.0 { 18.0 } else { 13.0 });
    p.text(rect.center(), Align2::CENTER_CENTER, initials(name), font, theme::TEXT);
}

/// The row after the last one in Edit order: add a channel or stream URL.
fn add_row(ui: &mut egui::Ui) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), ROW_HEIGHT), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let color = if resp.hovered() { theme::TEXT } else { theme::MUTED };
    if resp.hovered() {
        ui.painter().rect_filled(rect, 0, theme::RAISED);
    }
    let galley = ui.painter().layout_no_wrap("Add a channel or stream".into(), text::semibold(13.0), color);
    let left = rect.left() + 20.0;
    icons::paint(ui.painter(), Rect::from_center_size(pos2(left + 8.0, rect.center().y), Vec2::splat(14.0)), Icon::Plus, color);
    ui.painter().galley(pos2(left + 26.0, rect.center().y - galley.size().y / 2.0), galley, color);
    resp.clicked()
}
