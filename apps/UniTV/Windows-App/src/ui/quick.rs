//! Quick Access: the player on top and the favourite channels under it as
//! numbered tiles. "Edit order" lets tiles be dragged, removed and added.

use super::{child, section_title, GAP};
use crate::icons::{self, Icon};
use crate::theme::{self, Kind};
use crate::{text, App, VideoSpot};
use eframe::egui::{self, pos2, Align, Align2, Color32, Layout, Rect, Sense, Stroke, StrokeKind, Vec2};

/// Tiles per row, rows in view (more scroll), tile height and gap.
pub const COLS: usize = 8;
const ROWS: usize = 3;
const TILE_HEIGHT: f32 = 84.0;
const TILE_GAP: f32 = 12.0;
const HEADER_HEIGHT: f32 = 36.0;

enum TileAction {
    Play(usize),
    Edit(usize),
    Remove(usize),
    /// Move the tile at the first index to the second.
    Move(usize, usize),
}

impl App {
    pub(crate) fn quick_page(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) -> Option<VideoSpot> {
        let full = ui.available_rect_before_wrap();
        let w = full.width();
        let controls_h = self.controls_height();
        // Three rows of tiles in view; on short windows the grid gives up
        // rows (down to one) before the video gets very small.
        let rows_h = ROWS as f32 * (TILE_HEIGHT + TILE_GAP) - TILE_GAP;
        let room = full.height() - controls_h - GAP - HEADER_HEIGHT - 14.0;
        let grid_h = rows_h.min(room - 180.0).max(TILE_HEIGHT);
        let video_h = (room - grid_h).min(w * 9.0 / 16.0).max(80.0);

        let card = Rect::from_min_size(full.min, Vec2::new(w, video_h + controls_h));
        let spot = self.player_card(ui, ctx, card, "Pick a channel below");

        let header = Rect::from_min_size(pos2(full.left(), card.bottom() + GAP), Vec2::new(w, HEADER_HEIGHT));
        let shown = self.shown_quick();
        section_title(ui, pos2(header.left(), header.center().y - 13.0), "Quick Access channels", Some(shown.len()));
        let mut right = child(ui, header, Layout::right_to_left(Align::Center));
        let label = if self.quick.editing { "Done" } else { "Edit order" };
        if theme::button(&mut right, Kind::Outline, None, label, None, 36.0, true).clicked() {
            self.quick.editing = !self.quick.editing;
            self.quick.dragging = None;
        }
        if self.cfg.channels.is_empty() && !self.quick.editing {
            let r = Rect::from_min_size(pos2(full.left(), header.bottom() + 14.0), Vec2::new(w, grid_h));
            ui.painter().text(
                r.center(),
                Align2::CENTER_CENTER,
                "Add channels with the ☆ in the Live tab, or press Edit order to add your own.",
                text::regular(15.0),
                theme::MUTED,
            );
            return Some(spot);
        }
        let grid = Rect::from_min_size(pos2(full.left(), header.bottom() + 14.0), Vec2::new(w, grid_h));
        self.quick_grid(ui, grid, &shown);
        Some(spot)
    }

    /// Quick Access entries matching the search box, in order.
    fn shown_quick(&self) -> Vec<usize> {
        let needle = self.search[crate::Tab::Quick as usize].trim().to_lowercase();
        (0..self.cfg.channels.len())
            .filter(|&i| needle.is_empty() || self.cfg.channels[i].name.to_lowercase().contains(&needle))
            .collect()
    }

    fn quick_grid(&mut self, ui: &mut egui::Ui, rect: Rect, shown: &[usize]) {
        let tile_w = (rect.width() - TILE_GAP * (COLS as f32 - 1.0)) / COLS as f32;
        let mut action = None;
        let editing = self.quick.editing;
        let mut grid_ui = child(ui, rect, Layout::top_down(Align::Min));
        let mut tile_rects: Vec<(usize, Rect)> = Vec::new();
        egui::ScrollArea::vertical()
            .id_salt("quick_grid")
            .max_height(rect.height())
            .auto_shrink([false, false])
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
            .show(&mut grid_ui, |ui| {
                ui.spacing_mut().item_spacing = Vec2::splat(TILE_GAP);
                let tiles = shown.len() + usize::from(editing);
                for row in 0..tiles.div_ceil(COLS) {
                    ui.horizontal(|ui| {
                        for slot in row * COLS..((row + 1) * COLS).min(tiles) {
                            match shown.get(slot) {
                                Some(&idx) => {
                                    let (r, a) = self.quick_tile(ui, idx, tile_w);
                                    tile_rects.push((idx, r));
                                    if a.is_some() {
                                        action = a;
                                    }
                                }
                                None => {
                                    if add_tile(ui, tile_w) {
                                        self.open_editor(None);
                                    }
                                }
                            }
                        }
                    });
                }
            });
        self.quick.scroll_to_cursor = false;
        self.take_quick_drag(&ui.ctx().clone());

        // Dragging in Edit order: show where the tile would land; drop it there.
        if let Some(from) = self.quick.dragging {
            let pointer = ui.ctx().pointer_latest_pos();
            let target = pointer.and_then(|p| tile_rects.iter().find(|(_, r)| r.contains(p)).map(|(i, r)| (*i, *r)));
            if let Some((to, r)) = target.filter(|(to, _)| *to != from) {
                ui.painter().rect_stroke(r.expand(2.0), 13, Stroke::new(2.0_f32, theme::ACCENT), StrokeKind::Outside);
                if ui.ctx().input(|i| i.pointer.any_released()) {
                    action = Some(TileAction::Move(from, to));
                }
            }
            if ui.ctx().input(|i| i.pointer.any_released()) {
                self.quick.dragging = None;
            }
        }

        match action {
            Some(TileAction::Play(i)) => self.play_channel(i),
            Some(TileAction::Edit(i)) => self.open_editor(Some(i)),
            Some(TileAction::Remove(i)) => self.remove_channel(i),
            Some(TileAction::Move(from, to)) => {
                let ch = self.cfg.channels.remove(from);
                self.cfg.channels.insert(to, ch);
                self.quick.cursor = None;
                self.save_config();
            }
            None => {}
        }
    }

    /// One tile: number, name, playing marker. In Edit order it can be
    /// dragged and has edit / remove buttons.
    fn quick_tile(&self, ui: &mut egui::Ui, idx: usize, width: f32) -> (Rect, Option<TileAction>) {
        let ch = &self.cfg.channels[idx];
        let editing = self.quick.editing;
        let sense = if editing { Sense::click_and_drag() } else { Sense::click() };
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, TILE_HEIGHT), sense);
        let cursor = if editing { egui::CursorIcon::Grab } else { egui::CursorIcon::PointingHand };
        let resp = resp.on_hover_cursor(cursor);
        let hovered = ui.rect_contains_pointer(rect);
        let playing = self.quick_playing() == Some(idx);
        if self.quick.cursor == Some(idx) && self.quick.scroll_to_cursor {
            resp.scroll_to_me(None);
        }
        let dragged = self.quick.dragging == Some(idx);
        let painter = ui.painter_at(rect);
        let fill = match (playing, hovered) {
            (true, _) => theme::SELECTED_BG,
            (false, true) => theme::RAISED,
            (false, false) => theme::CARD,
        };
        let line = if playing { theme::ACCENT } else { theme::LINE };
        let alpha = if dragged { 0.4 } else { 1.0 };
        painter.rect(rect, 12, fill.gamma_multiply(alpha), Stroke::new(1.0_f32, line), StrokeKind::Inside);
        let num_color = if playing { theme::ACCENT } else { theme::MUTED };
        painter.text(rect.min + Vec2::new(14.0, 12.0), Align2::LEFT_TOP, (idx + 1).to_string(), text::regular(12.0), num_color);
        if playing && !editing {
            let bars = Rect::from_center_size(pos2(rect.right() - 20.0, rect.top() + 20.0), Vec2::splat(12.0));
            icons::paint(&painter, bars, Icon::Bars, theme::ACCENT);
        }
        let name = theme::fit_text(&painter, &ch.name, text::bold(13.0), theme::TEXT.gamma_multiply(alpha), width - 28.0, 3);
        painter.galley(pos2(rect.left() + 14.0, rect.bottom() - 12.0 - name.size().y), name, theme::TEXT);

        let mut action = None;
        if editing {
            if resp.drag_started() {
                // `quick` is borrowed immutably here; the grid notes it via memory.
                ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("quick_drag"), idx));
            }
            let corner = Rect::from_min_max(rect.left_top() + Vec2::new(6.0, 6.0), rect.right_top() + Vec2::new(-6.0, 32.0));
            let mut buttons = child(ui, corner, Layout::right_to_left(Align::Min));
            buttons.spacing_mut().item_spacing.x = 2.0;
            if theme::button(&mut buttons, Kind::Ghost, Some(Icon::Trash), "", None, 26.0, true).on_hover_text("Remove").clicked() {
                action = Some(TileAction::Remove(idx));
            }
            if theme::button(&mut buttons, Kind::Ghost, Some(Icon::Pencil), "", None, 26.0, true).on_hover_text("Edit").clicked() {
                action = Some(TileAction::Edit(idx));
            }
            let grip = Rect::from_center_size(pos2(rect.left() + 34.0, rect.top() + 19.0), Vec2::splat(12.0));
            icons::paint(&painter, grip, Icon::Grip, theme::DISABLED);
        } else if resp.clicked() {
            action = Some(TileAction::Play(idx));
        }
        resp.context_menu(|ui| {
            if ui.button("Play").clicked() {
                action = Some(TileAction::Play(idx));
                ui.close_menu();
            }
            if ui.button("Edit").clicked() {
                action = Some(TileAction::Edit(idx));
                ui.close_menu();
            }
            ui.separator();
            if ui.add_enabled(idx > 0, egui::Button::new("Move left")).clicked() {
                action = Some(TileAction::Move(idx, idx - 1));
                ui.close_menu();
            }
            let last = idx + 1 >= self.cfg.channels.len();
            if ui.add_enabled(!last, egui::Button::new("Move right")).clicked() {
                action = Some(TileAction::Move(idx, idx + 1));
                ui.close_menu();
            }
            ui.separator();
            if ui.button("Remove from Quick Access").clicked() {
                action = Some(TileAction::Remove(idx));
                ui.close_menu();
            }
        });
        (rect, action)
    }

    /// Play the tile `step` away (arrow keys) among the shown ones. Up/down
    /// past the grid's edge stay put, except down onto a shorter last row.
    pub(crate) fn move_quick_cursor(&mut self, step: isize) {
        let shown = self.shown_quick();
        if shown.is_empty() {
            return;
        }
        let from = self.quick.cursor.or(self.quick_playing()).and_then(|c| shown.iter().position(|&i| i == c));
        let last = shown.len() - 1;
        let to = match from {
            None => 0,
            Some(p) => {
                let target = p as isize + step;
                if target < 0 {
                    p
                } else if target as usize <= last {
                    target as usize
                } else if last / COLS > p / COLS {
                    last
                } else {
                    p
                }
            }
        };
        // Remembered even if it fails to play, so the next arrow moves on from it.
        self.quick.cursor = Some(shown[to]);
        self.quick.scroll_to_cursor = true;
        if self.quick_playing() != Some(shown[to]) {
            self.play_channel(shown[to]);
        }
    }

    /// Picks up a drag started on a tile this frame (see `quick_tile`).
    fn take_quick_drag(&mut self, ctx: &egui::Context) {
        if let Some(idx) = ctx.data_mut(|d| d.remove_temp::<usize>(egui::Id::new("quick_drag"))) {
            self.quick.dragging = Some(idx);
        }
    }
}

/// The tile after the last one in Edit order: add a channel or stream URL.
fn add_tile(ui: &mut egui::Ui, width: f32) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, TILE_HEIGHT), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let hovered = resp.hovered();
    let (fill, color) = if hovered { (theme::RAISED, theme::TEXT) } else { (Color32::TRANSPARENT, theme::MUTED) };
    ui.painter().rect(rect, 12, fill, Stroke::new(1.0_f32, theme::LINE_STRONG), StrokeKind::Inside);
    let galley = ui.painter().layout_no_wrap("Add".into(), text::semibold(13.0), color);
    let icon = Rect::from_center_size(rect.center() - Vec2::new(0.0, 10.0), Vec2::splat(16.0));
    icons::paint(ui.painter(), icon, Icon::Plus, color);
    ui.painter().galley(pos2(rect.center().x - galley.size().x / 2.0, rect.center().y + 4.0), galley, color);
    resp.clicked()
}
