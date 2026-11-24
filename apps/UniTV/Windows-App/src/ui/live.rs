//! The Live tab: categories, the channel list with what's on now, and a
//! side panel with a muted preview, Watch / Catch-up and the schedule.

use super::{child, clock, day_label, initials, GAP};
use crate::epg::{now_secs, Programme};
use crate::icons::{self, Icon};
use crate::images::Size;
use crate::theme::{self, Kind};
use crate::xtream::{group, LiveStream};
use crate::{text, App, Filter, LiveSort, Media, Tab, VideoSpot};
use eframe::egui::{self, pos2, Align, Align2, Color32, Layout, Rect, RichText, Sense, Stroke, StrokeKind, Vec2};

/// Default and smallest widths of the categories and the side panel, and
/// the smallest width of the channel list between them.
pub const CATEGORIES_WIDTH: f32 = 230.0;
pub const PANEL_WIDTH: f32 = 340.0;
const MIN_CATEGORIES: f32 = 160.0;
const MIN_PANEL: f32 = 260.0;
const MIN_LIST: f32 = 300.0;
const ROW_HEIGHT: f32 = 74.0;
const CATEGORY_ROW: f32 = 42.0;
/// "All channels" and "Favourites": always first, can't be moved.
const FIXED_CATEGORIES: usize = 2;

/// What a click in the list or panel asks for.
enum Do {
    Select(String),
    Watch(String),
    ToggleFav(String),
    Catchup(String, Programme),
}

impl App {
    /// Rebuilds the filtered, sorted channel list if its inputs changed.
    pub(crate) fn refresh_live_list(&mut self) {
        let Some(cat) = &self.catalog else {
            self.live.list = Default::default();
            return;
        };
        let search = self.search[Tab::Live as usize].trim().to_lowercase();
        let key = format!("{:?}|{search}|{:?}|{}", self.live.filter, self.live.sort, self.data_gen);
        if self.live.list.key == key {
            return;
        }
        let mut items: Vec<usize> = if !search.is_empty() {
            (0..cat.live.len()).filter(|&i| cat.live[i].name_lc.contains(&search)).collect()
        } else {
            match &self.live.filter {
                Filter::All => (0..cat.live.len()).collect(),
                Filter::Favourites => self
                    .cfg
                    .channels
                    .iter()
                    .filter(|c| c.custom_url.is_empty())
                    .filter_map(|c| cat.live_index.get(c.stream_id.trim()).copied())
                    .collect(),
                Filter::Category(id) => (0..cat.live.len()).filter(|&i| &cat.live[i].category_id == id).collect(),
            }
        };
        let favourites = self.live.filter == Filter::Favourites && search.is_empty();
        match self.live.sort {
            // Favourites keep their Quick Access order.
            LiveSort::Number if favourites => {}
            LiveSort::Number => items.sort_by_key(|&i| cat.live[i].num),
            LiveSort::Name => items.sort_by_cached_key(|&i| cat.live[i].title.to_lowercase()),
            LiveSort::Added => items.sort_by_key(|&i| std::cmp::Reverse(cat.live[i].added)),
        }
        self.live.list = crate::ListCache { key, items };
    }

    /// Moves the selection (and preview) up or down the list.
    pub(crate) fn move_live_selection(&mut self, step: isize) {
        self.refresh_live_list();
        let Some(cat) = &self.catalog else { return };
        let list = &self.live.list.items;
        if list.is_empty() {
            return;
        }
        let from = self.live.selected.as_ref().and_then(|id| list.iter().position(|&i| &cat.live[i].id == id));
        let to = match from {
            None => 0,
            Some(p) => (p as isize + step).clamp(0, list.len() as isize - 1) as usize,
        };
        let id = cat.live[list[to]].id.clone();
        self.live.scroll_to_selected = true;
        self.select_live(id);
    }

    fn select_live(&mut self, id: String) {
        let playing = matches!(&self.now, Some(n) if n.media == Media::Live { id: id.clone() }) && self.is_playing();
        self.live.selected = Some(id.clone());
        if !playing {
            self.play_live(&id, true);
        }
    }

    pub(crate) fn live_page(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) -> Option<VideoSpot> {
        self.refresh_live_list();
        let full = ui.available_rect_before_wrap();
        let guide = self.live.guide;
        // Widths as last dragged, shrunk if the window is too narrow.
        let panel_w = if guide { 0.0 } else { self.cfg.live_panel_width.max(MIN_PANEL) };
        let room = full.width() - MIN_LIST - GAP * if guide { 1.0 } else { 2.0 };
        let cats_w = self.cfg.live_categories_width.max(MIN_CATEGORIES).min((room - panel_w).max(MIN_CATEGORIES));
        let panel_w = if guide { 0.0 } else { panel_w.min((room - cats_w).max(MIN_PANEL)) };

        let cats = Rect::from_min_size(full.min, Vec2::new(cats_w, full.height()));
        self.live_categories(ui, cats);
        let rest = Rect::from_min_max(pos2(cats.right() + GAP, full.top()), full.max);
        let left_gap = Rect::from_min_max(pos2(cats.right(), full.top()), pos2(rest.left(), full.bottom()));
        if let Some(dx) = divider(ui, left_gap, "live_divider_left") {
            self.cfg.live_categories_width = (cats_w + dx).clamp(MIN_CATEGORIES, (room - panel_w).max(MIN_CATEGORIES));
        }
        if guide {
            self.guide_view(ui, rest);
            self.save_widths(ui);
            return None;
        }
        let list = Rect::from_min_max(rest.min, pos2(rest.right() - panel_w - GAP, rest.bottom()));
        let panel = Rect::from_min_max(pos2(list.right() + GAP, rest.top()), rest.max);
        let right_gap = Rect::from_min_max(pos2(list.right(), full.top()), pos2(panel.left(), full.bottom()));
        if let Some(dx) = divider(ui, right_gap, "live_divider_right") {
            self.cfg.live_panel_width = (panel_w - dx).clamp(MIN_PANEL, (room - cats_w).max(MIN_PANEL));
        }
        self.save_widths(ui);
        let mut todo = self.live_list(ui, list);
        let (spot, panel_todo) = self.live_panel(ui, ctx, panel);
        todo = todo.or(panel_todo);
        match todo {
            Some(Do::Select(id)) => self.select_live(id),
            Some(Do::Watch(id)) => {
                self.live.selected = Some(id.clone());
                self.watch_live(&id);
            }
            Some(Do::ToggleFav(id)) => self.toggle_quick(&id),
            Some(Do::Catchup(id, prog)) => self.play_catchup(&id, &prog),
            None => {}
        }
        spot
    }

    /// Saves the section widths once a divider is let go.
    fn save_widths(&mut self, ui: &egui::Ui) {
        let dragging = ui.ctx().data(|d| d.get_temp::<bool>(egui::Id::new("live_divider_dragged"))).unwrap_or(false);
        if dragging && ui.ctx().input(|i| i.pointer.any_released()) {
            ui.ctx().data_mut(|d| d.remove::<bool>(egui::Id::new("live_divider_dragged")));
            self.save_config();
        }
    }

    /// The categories card: All, Favourites, then the provider's groups in
    /// the viewer's order. Groups are moved by dragging their handle.
    pub(crate) fn live_categories(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let Some(cat) = &self.catalog else { return };
        ui.painter().rect(rect, 14, theme::CARD, Stroke::new(1.0_f32, theme::LINE), StrokeKind::Inside);
        ui.painter().text(rect.min + Vec2::new(20.0, 18.0), Align2::LEFT_TOP, "CATEGORIES", text::semibold(12.0), theme::MUTED);
        let favs = self.cfg.channels.iter().filter(|c| c.custom_url.is_empty()).count();
        let mut entries: Vec<(Filter, String, usize)> =
            vec![(Filter::All, "All channels".into(), cat.live.len()), (Filter::Favourites, "Favourites".into(), favs)];
        entries.extend(self.ordered_live_categories().into_iter().map(|c| (Filter::Category(c.id.clone()), c.name.clone(), c.count)));
        let movable = entries.len() - FIXED_CATEGORIES;
        let searching = !self.search[Tab::Live as usize].trim().is_empty();
        let list = Rect::from_min_max(rect.min + Vec2::new(10.0, 46.0), rect.max - Vec2::new(10.0, 10.0));
        let ctx = ui.ctx().clone();
        let pointer = ctx.pointer_latest_pos();
        let drag = self.live.category_drag.clone();
        // Where the dragged category would land, among the movable ones.
        let mut target = drag.as_ref().map(|d| d.from);
        let mut picked = None;
        let mut picked_up = None;
        let mut origin = list.top();
        let mut list_ui = child(ui, list, Layout::top_down(Align::Min));
        egui::ScrollArea::vertical().id_salt("live_categories").auto_shrink([false, false]).show_rows(
            &mut list_ui,
            CATEGORY_ROW,
            entries.len(),
            |ui, range| {
                ui.spacing_mut().item_spacing.y = 0.0;
                origin = ui.cursor().top() - range.start as f32 * CATEGORY_ROW;
                if let (Some(d), Some(ptr)) = (&drag, pointer) {
                    let slot = ((ptr.y - d.grab - origin) / CATEGORY_ROW).round() as isize - FIXED_CATEGORIES as isize;
                    target = Some(slot.clamp(0, movable as isize - 1) as usize);
                    // Scroll while held near the top or bottom edge.
                    let edge = 28.0;
                    if ptr.y < list.top() + edge {
                        ui.scroll_with_delta(Vec2::new(0.0, 8.0));
                    } else if ptr.y > list.bottom() - edge {
                        ui.scroll_with_delta(Vec2::new(0.0, -8.0));
                    }
                }
                for row in range {
                    let (filter, name, count) = &entries[row];
                    let (slot, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), CATEGORY_ROW), Sense::click());
                    let k = row.checked_sub(FIXED_CATEGORIES);
                    // Rows between where the dragged one was and where it
                    // would go slide over by one, smoothly.
                    let shift = match (k, &drag, target) {
                        (Some(k), Some(d), Some(t)) if d.from < t && k > d.from && k <= t => -CATEGORY_ROW,
                        (Some(k), Some(d), Some(t)) if t < d.from && k >= t && k < d.from => CATEGORY_ROW,
                        _ => 0.0,
                    };
                    let shift = ctx.animate_value_with_time(egui::Id::new(("category_shift", row)), shift, 0.14);
                    let being_dragged = matches!((k, &drag), (Some(k), Some(d)) if k == d.from);
                    if being_dragged {
                        continue;
                    }
                    let r = slot.translate(Vec2::new(0.0, shift));
                    let on = !searching && &self.live.filter == filter;
                    let hovered = drag.is_none() && resp.hovered();
                    let fill = if on {
                        theme::ACCENT_SOFT
                    } else if hovered {
                        theme::RAISED
                    } else {
                        Color32::TRANSPARENT
                    };
                    match k {
                        Some(k) => {
                            let handle = Rect::from_min_size(slot.min, Vec2::new(28.0, CATEGORY_ROW));
                            let grip = ui.interact(handle, ui.id().with(("category_handle", row)), Sense::drag());
                            let color = if grip.hovered() && drag.is_none() { theme::TEXT } else { theme::DISABLED };
                            category_row(ui.painter(), r, name, *count, on, fill, Icon::Grip, color, hovered);
                            if grip.drag_started() {
                                if let Some(ptr) = pointer {
                                    picked_up = Some(crate::CategoryDrag { from: k, grab: ptr.y - slot.top() });
                                }
                            }
                            grip.on_hover_cursor(egui::CursorIcon::Grab).on_hover_text("Drag to move");
                        }
                        None => {
                            let icon = if row == 0 { Icon::List } else { Icon::Star };
                            let color = if on { theme::ACCENT } else { theme::MUTED };
                            category_row(ui.painter(), r, name, *count, on, fill, icon, color, hovered);
                        }
                    }
                    if drag.is_none() && resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                        picked = Some(filter.clone());
                    }
                }
            },
        );

        if let Some(d) = &drag {
            ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
            ctx.request_repaint();
            // Where it will land: a soft outline in the gap.
            if let Some(t) = target {
                let gap_y = origin + (t + FIXED_CATEGORIES) as f32 * CATEGORY_ROW;
                let gap_y = ctx.animate_value_with_time(egui::Id::new("category_gap"), gap_y, 0.1);
                let gap = Rect::from_min_size(pos2(list.left(), gap_y), Vec2::new(list.width() - 10.0, CATEGORY_ROW)).shrink2(Vec2::new(2.0, 3.0));
                ui.painter().with_clip_rect(list).rect(
                    gap,
                    8,
                    theme::ACCENT_SOFT.gamma_multiply(0.5),
                    Stroke::new(1.0_f32, theme::SELECTED_LINE),
                    StrokeKind::Inside,
                );
            }
            // The picked-up row floats under the pointer, lifted.
            if let (Some(ptr), Some((_, name, count))) = (pointer, entries.get(d.from + FIXED_CATEGORIES)) {
                let lift = ctx.animate_bool_with_time(egui::Id::new("category_lift"), true, 0.12);
                let y = (ptr.y - d.grab).clamp(list.top() - 6.0, list.bottom() - CATEGORY_ROW + 6.0);
                let r = Rect::from_min_size(pos2(list.left(), y), Vec2::new(list.width() - 10.0, CATEGORY_ROW)).expand(3.0 * lift);
                let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("category_drag")));
                let shadow = egui::epaint::Shadow { offset: [0, 6], blur: 18, spread: 0, color: Color32::from_black_alpha((150.0 * lift) as u8) };
                p.add(shadow.as_shape(r, 9));
                p.rect(r, 9, theme::RAISED, Stroke::new(1.5_f32, theme::ACCENT), StrokeKind::Inside);
                category_row(&p, r, name, *count, false, Color32::TRANSPARENT, Icon::Grip, theme::ACCENT, false);
            }
            if ctx.input(|i| i.pointer.any_released()) {
                if let Some(t) = target.filter(|&t| t != d.from) {
                    let mut ids: Vec<String> = self.ordered_live_categories().into_iter().map(|c| c.id.clone()).collect();
                    let id = ids.remove(d.from);
                    ids.insert(t, id);
                    self.cfg.live_category_order = ids;
                    self.save_config();
                }
                self.live.category_drag = None;
            }
        } else {
            ctx.animate_bool_with_time(egui::Id::new("category_lift"), false, 0.0);
        }
        if picked_up.is_some() {
            self.live.category_drag = picked_up;
        }
        if let Some(f) = picked {
            self.live.filter = f;
            self.search[Tab::Live as usize].clear();
        }
    }

    /// The provider's live categories that have channels, in the viewer's
    /// order (ones never moved keep the provider's order, after the rest).
    fn ordered_live_categories(&self) -> Vec<&crate::xtream::Category> {
        let Some(cat) = &self.catalog else { return Vec::new() };
        let rank: std::collections::HashMap<&str, usize> =
            self.cfg.live_category_order.iter().enumerate().map(|(i, id)| (id.as_str(), i)).collect();
        let mut cats: Vec<&crate::xtream::Category> = cat.live_categories.iter().filter(|c| c.count > 0).collect();
        cats.sort_by_key(|c| rank.get(c.id.as_str()).copied().unwrap_or(usize::MAX));
        cats
    }

    /// Title, "Live now", sort and guide buttons, then the rows.
    fn live_list(&mut self, ui: &mut egui::Ui, rect: Rect) -> Option<Do> {
        let cat = self.catalog.as_ref()?;
        let search = self.search[Tab::Live as usize].trim().to_string();
        let title = if !search.is_empty() {
            format!("Results for “{search}”")
        } else {
            match &self.live.filter {
                Filter::All => "All channels".to_string(),
                Filter::Favourites => "Favourites".to_string(),
                Filter::Category(id) => cat.live_category(id).to_string(),
            }
        };
        let header = Rect::from_min_size(rect.min, Vec2::new(rect.width(), 40.0));
        let mut todo = None;
        let mut head = child(ui, header, Layout::left_to_right(Align::Center));
        head.spacing_mut().item_spacing.x = 14.0;
        let title_w = (header.width() - 330.0).max(120.0);
        let g = theme::fit_text(head.painter(), &title, text::bold(20.0), theme::TEXT, title_w, 1);
        let (r, _) = head.allocate_exact_size(g.size(), Sense::hover());
        head.painter().galley(r.min, g, theme::TEXT);
        let (dot, _) = head.allocate_exact_size(Vec2::new(8.0, 8.0), Sense::hover());
        head.painter().circle_filled(dot.center(), 4.0, theme::LIVE);
        head.add_space(-8.0);
        head.label(RichText::new(format!("Live now · {}", clock(now_secs()))).size(13.0).color(theme::MUTED));
        head.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            if theme::button(ui, Kind::Outline, Some(Icon::Guide), "TV guide", None, 38.0, true).clicked() {
                self.live.guide = true;
            }
            let sort = match self.live.sort {
                LiveSort::Number => "Sort: Number",
                LiveSort::Name => "Sort: Name",
                LiveSort::Added => "Sort: Newest",
            };
            if theme::button(ui, Kind::Outline, None, sort, None, 38.0, true).clicked() {
                self.live.sort = match self.live.sort {
                    LiveSort::Number => LiveSort::Name,
                    LiveSort::Name => LiveSort::Added,
                    LiveSort::Added => LiveSort::Number,
                };
            }
        });

        let card = Rect::from_min_max(pos2(rect.left(), header.bottom() + 14.0), rect.max);
        ui.painter().rect(card, 14, theme::CARD, Stroke::new(1.0_f32, theme::LINE), StrokeKind::Inside);
        let items = self.live.list.items.clone();
        if items.is_empty() {
            let msg = match (&self.live.filter, search.is_empty()) {
                (Filter::Favourites, true) => "No favourites yet. Press ☆ on a channel to add it.",
                _ => "No channels here.",
            };
            super::message(ui, card, msg);
            return None;
        }
        let inner = card.shrink(1.0);
        let mut list_ui = child(ui, inner, Layout::top_down(Align::Min));
        list_ui.set_clip_rect(inner);
        let mut scroll = egui::ScrollArea::vertical().id_salt("live_list").auto_shrink([false, false]);
        if self.live.scroll_to_selected {
            self.live.scroll_to_selected = false;
            if let Some(pos) = self.live.selected.as_ref().and_then(|id| items.iter().position(|&i| &cat.live[i].id == id)) {
                let offset = (pos as f32 * ROW_HEIGHT - inner.height() / 2.0 + ROW_HEIGHT / 2.0).max(0.0);
                scroll = scroll.vertical_scroll_offset(offset);
            }
        }
        scroll.show_rows(&mut list_ui, ROW_HEIGHT, items.len(), |ui, range| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for i in range {
                let s = &self.catalog.as_ref().unwrap().live[items[i]];
                if let Some(t) = self.live_row(ui, s.clone(), i + 1 == items.len()) {
                    todo = Some(t);
                }
            }
        });
        todo
    }

    fn live_row(&mut self, ui: &mut egui::Ui, s: LiveStream, last: bool) -> Option<Do> {
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), ROW_HEIGHT), Sense::click());
        let selected = self.live.selected.as_deref() == Some(s.id.as_str());
        let hovered = resp.hovered();
        let p = ui.painter().clone();
        if selected {
            p.rect_filled(rect, 0, theme::ACCENT_SOFT);
            p.rect_filled(Rect::from_min_size(rect.min, Vec2::new(3.0, rect.height())), 0, theme::ACCENT);
        } else if hovered {
            p.rect_filled(rect, 0, theme::RAISED);
        }
        if !last {
            p.hline(rect.x_range(), rect.bottom() - 0.5, Stroke::new(1.0_f32, theme::LINE));
        }
        let cy = rect.center().y;
        p.text(pos2(rect.left() + 20.0, cy), Align2::LEFT_CENTER, s.num.to_string(), text::regular(13.0), theme::MUTED);

        let logo = Rect::from_center_size(pos2(rect.left() + 80.0, cy), Vec2::splat(48.0));
        self.channel_logo(&p, logo, &s);

        let star_rect = Rect::from_center_size(pos2(rect.right() - 36.0, cy), Vec2::splat(36.0));
        let name_x = logo.right() + 14.0;
        let name_w = (star_rect.left() - 12.0 - name_x).max(40.0);
        let has_q = !s.quality.is_empty();
        let line_h = 19.0;
        let ty = if has_q { cy - line_h + 1.0 } else { cy - line_h / 2.0 };
        let id = ui.id().with(("live_name", &s.id));
        theme::marquee(&p, pos2(name_x, ty), name_w, &s.title, text::bold(14.0), theme::TEXT, hovered, id);
        if has_q {
            p.text(pos2(name_x, cy + 3.0), Align2::LEFT_TOP, &s.quality, text::semibold(11.0), theme::MUTED);
        }


        let fav = self.quick_index(&s.id).is_some();
        let star = theme::star(ui, star_rect, fav, ui.id().with(("live_star", &s.id)));
        if star.clicked() {
            return Some(Do::ToggleFav(s.id.clone()));
        }
        let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        let mut todo = None;
        resp.context_menu(|ui| {
            if ui.button("Watch").clicked() {
                todo = Some(Do::Watch(s.id.clone()));
                ui.close_menu();
            }
            let label = if fav { "Remove from Quick Access" } else { "Add to Quick Access" };
            if ui.button(label).clicked() {
                todo = Some(Do::ToggleFav(s.id.clone()));
                ui.close_menu();
            }
        });
        if resp.double_clicked() {
            return Some(Do::Watch(s.id.clone()));
        }
        if resp.clicked() {
            return Some(Do::Select(s.id.clone()));
        }
        todo
    }

    /// A channel's logo on a tinted tile, or its initials while it loads.
    pub(crate) fn channel_logo(&mut self, p: &egui::Painter, rect: Rect, s: &LiveStream) {
        let tex = self.images.get(&s.icon, Size::Logo);
        p.rect_filled(rect, 10, theme::placeholder(&s.title));
        match tex {
            Some(tex) => theme::image_contain(p, rect.shrink(6.0), &tex),
            None => {
                let font = text::bold(if rect.width() > 60.0 { 22.0 } else { 14.0 });
                p.text(rect.center(), Align2::CENTER_CENTER, initials(&s.title), font, theme::TEXT);
            }
        }
    }

    /// Preview, the selected channel's name, Watch / Catch-up and its schedule.
    fn live_panel(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, rect: Rect) -> (Option<VideoSpot>, Option<Do>) {
        ui.painter().rect(rect, 14, theme::CARD, Stroke::new(1.0_f32, theme::LINE), StrokeKind::Inside);
        let inner = rect.shrink(16.0);
        let preview = Rect::from_min_size(inner.min, Vec2::new(inner.width(), inner.width() * 9.0 / 16.0));
        ui.painter().rect_filled(preview, 10, Color32::BLACK);
        let Some(s) = self.live.selected.as_ref().and_then(|id| self.catalog.as_ref()?.live(id)).cloned() else {
            super::message(ui, preview, "Pick a channel");
            return (None, None);
        };
        let playing = matches!(&self.now, Some(n) if n.media == Media::Live { id: s.id.clone() }) && self.is_playing();
        let mut spot = None;
        if playing {
            let badge = theme::badge(ui.painter(), preview.min + Vec2::new(10.0, 10.0), "● LIVE", Color32::BLACK, Color32::WHITE, false);
            let resp = ui.interact(preview, ui.id().with("preview"), Sense::click());
            if resp.double_clicked() {
                self.unpreview();
                self.set_fullscreen(ctx, true);
            }
            spot = Some(VideoSpot { rect: preview, holes: vec![badge], radius: 10.0, round_bottom: true });
        } else {
            let logo = Rect::from_center_size(preview.center(), Vec2::splat(72.0));
            self.channel_logo(&ui.painter().clone(), logo, &s);
            let msg = if self.reconnect_at.is_some() { "Reconnecting…" } else { "Click the channel to preview" };
            ui.painter().text(pos2(preview.center().x, preview.bottom() - 18.0), Align2::CENTER_CENTER, msg, text::regular(12.0), theme::MUTED);
        }

        // Volume under the preview.
        let sound = Rect::from_min_size(pos2(inner.left(), preview.bottom() + 8.0), Vec2::new(inner.width(), 36.0));
        let mut sound_ui = child(ui, sound, Layout::right_to_left(Align::Center));
        sound_ui.spacing_mut().item_spacing.x = 6.0;
        self.volume_widgets(&mut sound_ui, inner.width() - 48.0, 36.0);
        let mut y = sound.bottom() + 12.0;
        let sub = if s.quality.is_empty() { format!("Channel {}", s.num) } else { format!("Channel {} · {}", s.num, s.quality) };
        ui.painter().text(pos2(inner.left(), y), Align2::LEFT_TOP, sub, text::regular(12.0), theme::MUTED);
        y += 20.0;
        let name = theme::fit_text(ui.painter(), &s.title, text::bold(20.0), theme::TEXT, inner.width(), 2);
        let name_h = name.size().y;
        ui.painter().galley(pos2(inner.left(), y), name, theme::TEXT);
        y += name_h + 14.0;

        let mut todo = None;
        let buttons = Rect::from_min_size(pos2(inner.left(), y), Vec2::new(inner.width(), 46.0));
        let mut row = child(ui, buttons, Layout::left_to_right(Align::Center));
        row.spacing_mut().item_spacing.x = 10.0;
        let has_archive = s.archive_days > 0;
        let catchup_w = 124.0;
        if theme::accent_button(&mut row, Some(Icon::Play), "Watch", 46.0, inner.width() - catchup_w - 10.0, true).clicked() {
            todo = Some(Do::Watch(s.id.clone()));
        }
        let catchup = theme::wide_button(&mut row, Kind::Soft, Some(Icon::Catchup), "Catch-up", None, 46.0, has_archive, catchup_w);
        let catchup = if has_archive {
            catchup.on_hover_text(format!("Programmes of the last {} days", s.archive_days))
        } else {
            catchup.on_disabled_hover_text("Your provider doesn't keep recordings of this channel")
        };
        if catchup.clicked() {
            self.live.catchup = !self.live.catchup;
        }
        if self.live.catchup && has_archive {
            row.painter().rect_stroke(catchup.rect, 10, Stroke::new(1.0_f32, theme::ACCENT), StrokeKind::Inside);
        }
        y += 46.0 + 14.0;
        ui.painter().hline(inner.x_range(), y, Stroke::new(1.0_f32, theme::LINE));
        y += 4.0;

        let list = Rect::from_min_max(pos2(inner.left(), y), inner.max);
        let now = now_secs();
        let progs: Vec<Programme> = self.guide.as_ref().map(|g| g.programmes(&s.epg_id).to_vec()).unwrap_or_default();
        let catchup_mode = self.live.catchup && has_archive;
        let shown: Vec<&Programme> = if catchup_mode {
            let oldest = now - s.archive_days as i64 * 86400;
            progs.iter().rev().filter(|p| p.stop <= now && p.start >= oldest).collect()
        } else {
            progs.iter().filter(|p| p.stop > now).take(30).collect()
        };
        if shown.is_empty() {
            let msg = if catchup_mode { "No past programmes in the guide." } else { "No programme info for this channel." };
            ui.painter().text(pos2(list.center().x, list.top() + 30.0), Align2::CENTER_CENTER, msg, text::regular(13.0), theme::MUTED);
            return (spot, todo);
        }
        let mut list_ui = child(ui, list, Layout::top_down(Align::Min));
        egui::ScrollArea::vertical().id_salt(("live_schedule", &s.id, catchup_mode)).auto_shrink([false, false]).show(&mut list_ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for (k, prog) in shown.iter().enumerate() {
                let (r, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 58.0), Sense::click());
                let on_now = prog.start <= now && now < prog.stop;
                let clickable = catchup_mode || on_now;
                if clickable && resp.hovered() {
                    ui.painter().rect_filled(r, 8, theme::RAISED);
                }
                let p = ui.painter();
                let time_color = if on_now { theme::ACCENT } else { theme::MUTED };
                p.text(pos2(r.left() + 2.0, r.top() + 12.0), Align2::LEFT_TOP, clock(prog.start), text::regular(13.0), time_color);
                let tx = r.left() + 56.0;
                let t = theme::fit_text(p, &prog.title, text::semibold(14.0), theme::TEXT, r.right() - tx - 4.0, 1);
                p.galley(pos2(tx, r.top() + 10.0), t, theme::TEXT);
                let note = if catchup_mode {
                    format!("{} · {} min", day_label(prog.start), prog.minutes())
                } else if on_now {
                    "On now".to_string()
                } else if k <= 1 {
                    "Up next".to_string()
                } else {
                    "Later".to_string()
                };
                p.text(pos2(tx, r.top() + 32.0), Align2::LEFT_TOP, note, text::regular(12.0), theme::MUTED);
                if k + 1 < shown.len() {
                    p.hline(r.x_range(), r.bottom() - 0.5, Stroke::new(1.0_f32, theme::LINE));
                }
                let resp = if prog.desc.is_empty() { resp } else { resp.on_hover_text(&prog.desc) };
                if clickable && resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    todo = Some(if catchup_mode { Do::Catchup(s.id.clone(), (*prog).clone()) } else { Do::Watch(s.id.clone()) });
                }
            }
        });
        (spot, todo)
    }
}

/// One category row: an icon on the left (the drag handle, or the icon of
/// the fixed rows), the name and the count.
#[allow(clippy::too_many_arguments)]
fn category_row(
    p: &egui::Painter,
    r: Rect,
    name: &str,
    count: usize,
    on: bool,
    fill: Color32,
    icon: Icon,
    icon_color: Color32,
    hovered: bool,
) {
    p.rect_filled(r.shrink2(Vec2::new(0.0, 1.0)), 8, fill);
    icons::paint(p, Rect::from_center_size(pos2(r.left() + 15.0, r.center().y), Vec2::splat(13.0)), icon, icon_color);
    let color = if on { theme::ACCENT } else { theme::TEXT };
    let font = if on { text::semibold(14.0) } else { text::regular(14.0) };
    let n = p.layout_no_wrap(group(count), text::regular(12.0), if on { theme::ACCENT } else { theme::MUTED });
    let width = r.width() - n.size().x - 52.0;
    let id = egui::Id::new(("category_name", name));
    theme::marquee(p, pos2(r.left() + 30.0, r.center().y - 10.0), width, name, font, color, hovered, id);
    p.galley(pos2(r.right() - 10.0 - n.size().x, r.center().y - n.size().y / 2.0), n, theme::MUTED);
}

/// A draggable divider in the gap `rect` between two sections. Returns how
/// far it was dragged this frame.
fn divider(ui: &mut egui::Ui, rect: Rect, id: &str) -> Option<f32> {
    let resp = ui.interact(rect, egui::Id::new(id), Sense::drag()).on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
    let active = resp.hovered() || resp.dragged();
    let shown = ui.ctx().animate_bool_with_time(egui::Id::new((id, "shown")), active, 0.12);
    if shown > 0.0 {
        let line = Rect::from_center_size(rect.center(), Vec2::new(3.0, (rect.height() * 0.3).max(60.0)));
        let color = if resp.dragged() { theme::ACCENT } else { theme::LINE_STRONGER };
        ui.painter().rect_filled(line, 2, color.gamma_multiply(shown));
    }
    if resp.dragged() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
        ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("live_divider_dragged"), true));
        let dx = resp.drag_delta().x;
        return (dx != 0.0).then_some(dx);
    }
    None
}
