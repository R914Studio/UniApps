//! The Series tab: posters with category chips on the left, and the picked
//! series on the right with Resume, its seasons and episodes.

use super::movies::{chip_entries, chips_row, open_trailer, poster, POSTER_GAP};
use super::{child, format_minutes, section_title, GAP};
use crate::epg::now_secs;
use crate::icons::{self, Icon};
use crate::images::Size;
use crate::library::episode_key;
use crate::theme::{self, Kind};
use crate::xtream::{Episode, Series, SeriesInfo};
use crate::{text, App, Filter, ListCache, Media, NowPlaying, Tab, VideoSpot, VodSort};
use eframe::egui::{self, pos2, Align, Align2, Color32, Layout, Rect, Sense, Stroke, StrokeKind, Vec2};

const PANEL_WIDTH: f32 = 380.0;
const POSTER_MIN_W: f32 = 150.0;
const POSTER_TEXT: f32 = 50.0;
const CHIPS_HEIGHT: f32 = 36.0;
const EPISODE_ROW: f32 = 64.0;
/// "NEW EP" when the series changed this recently.
const NEW_EP_SECS: i64 = 7 * 86400;

enum Do {
    Select(String),
    Play(String, Episode, bool),
    ToggleFav(String),
    Season(u32),
    Filter(Filter),
    Sort,
    Trailer(String),
    Download(String, Episode),
}

impl App {
    fn refresh_series_list(&mut self) {
        let Some(cat) = &self.catalog else {
            self.series.list = Default::default();
            return;
        };
        let search = self.search[Tab::Series as usize].trim().to_lowercase();
        let key = format!("{:?}|{search}|{:?}|{}", self.series.filter, self.series.sort, self.data_gen);
        if self.series.list.key == key {
            return;
        }
        let mut items: Vec<usize> = if !search.is_empty() {
            (0..cat.series.len()).filter(|&i| cat.series[i].name_lc.contains(&search)).collect()
        } else {
            match &self.series.filter {
                Filter::All => (0..cat.series.len()).collect(),
                Filter::Favourites => self.library.fav_series.iter().filter_map(|id| cat.series_index.get(id).copied()).collect(),
                Filter::Category(id) => (0..cat.series.len()).filter(|&i| &cat.series[i].category_id == id).collect(),
            }
        };
        let s = &cat.series;
        match self.series.sort {
            VodSort::Added => items.sort_by_key(|&i| std::cmp::Reverse(s[i].last_modified)),
            VodSort::Name => items.sort_by_cached_key(|&i| s[i].title.to_lowercase()),
            VodSort::Rating => items.sort_by(|&a, &b| s[b].rating.total_cmp(&s[a].rating)),
            VodSort::Year => items.sort_by(|&a, &b| s[b].year.cmp(&s[a].year)),
        }
        self.series.list = ListCache { key, items };
    }

    /// Returns where the video goes when the series playing is shown in the panel.
    pub(crate) fn series_page(&mut self, ui: &mut egui::Ui) -> Option<VideoSpot> {
        self.refresh_series_list();
        let cat = self.catalog.as_ref()?;
        let full = ui.available_rect_before_wrap();
        let panel_w = PANEL_WIDTH.min(full.width() * 0.4);
        let grid_rect = Rect::from_min_max(full.min, pos2(full.right() - panel_w - GAP, full.bottom()));
        let panel = Rect::from_min_max(pos2(grid_rect.right() + GAP, full.top()), full.max);
        let items = self.series.list.items.clone();
        let searching = !self.search[Tab::Series as usize].trim().is_empty();
        let entries = chip_entries(&cat.series_categories, self.library.fav_series.len());
        // The panel shows the picked series, else the first one in the grid.
        let shown = self
            .series
            .selected
            .as_ref()
            .and_then(|id| cat.series(id))
            .or_else(|| items.first().map(|&i| &cat.series[i]))
            .cloned();

        let mut todo = None;
        let mut spot = None;
        let w = grid_rect.width();
        // Header: title and count, sort; chips under it.
        let title = if searching { "Results" } else { "Series" };
        section_title(ui, grid_rect.min + Vec2::new(0.0, 6.0), title, Some(items.len()));
        let sort_rect = Rect::from_min_size(grid_rect.min + Vec2::new(w - 220.0, 0.0), Vec2::new(220.0, 38.0));
        let mut sort_ui = child(ui, sort_rect, Layout::right_to_left(Align::Center));
        let label = format!("Sort: {}", if self.series.sort == VodSort::Added { "Recently updated" } else { self.series.sort.label() });
        if theme::button(&mut sort_ui, Kind::Outline, Some(Icon::Sort), &label, None, 38.0, true).clicked() {
            todo = Some(Do::Sort);
        }
        let mut top = grid_rect.top() + 48.0;
        if !searching {
            let chips = Rect::from_min_size(pos2(grid_rect.left(), top), Vec2::new(w, CHIPS_HEIGHT + 4.0));
            if let Some(f) = chips_row(ui, chips, &entries, &self.series.filter, "series_chips") {
                todo = Some(Do::Filter(f));
            }
            top += CHIPS_HEIGHT + 18.0;
        }

        let grid = Rect::from_min_max(pos2(grid_rect.left(), top), grid_rect.max);
        let cols = (((w + POSTER_GAP) / (POSTER_MIN_W + POSTER_GAP)).floor() as usize).max(2);
        let poster_w = (w - POSTER_GAP * (cols as f32 - 1.0)) / cols as f32;
        let row_h = poster_w * 1.5 + POSTER_TEXT + POSTER_GAP;
        let rows = items.len().div_ceil(cols);
        let mut grid_ui = child(ui, grid, Layout::top_down(Align::Min));
        grid_ui.set_clip_rect(grid.intersect(ui.clip_rect()));
        let mut scroll = egui::ScrollArea::vertical().auto_shrink([false, false]).id_salt("series_grid");
        if std::mem::take(&mut self.series.scroll_top) {
            scroll = scroll.vertical_scroll_offset(0.0);
        }
        scroll.show_viewport(&mut grid_ui, |ui, view| {
            ui.allocate_exact_size(Vec2::new(w, rows as f32 * row_h), Sense::hover());
            let origin = ui.min_rect().min;
            let first = (view.top() / row_h).floor().max(0.0) as usize;
            let last = ((view.bottom() / row_h).ceil() as usize + 1).min(rows);
            for row in first..last {
                for col in 0..cols {
                    let Some(&i) = items.get(row * cols + col) else { break };
                    let s = self.catalog.as_ref().unwrap().series[i].clone();
                    let selected = shown.as_ref().is_some_and(|x| x.id == s.id);
                    let pos = origin + Vec2::new(col as f32 * (poster_w + POSTER_GAP), row as f32 * row_h);
                    if let Some(t) = self.series_poster(ui, pos, poster_w, &s, selected) {
                        todo = Some(t);
                    }
                }
            }
        });
        if items.is_empty() {
            let msg = if self.series.filter == Filter::Favourites && !searching { "No favourite series yet. Press ☆ on a series to add it." } else { "No series here." };
            super::message(ui, grid, msg);
        }

        if let Some(s) = shown {
            if let Some(t) = self.series_panel(ui, panel, &s, &mut spot) {
                todo = Some(t);
            }
        } else {
            ui.painter().rect(panel, 16, theme::CARD, Stroke::new(1.0_f32, theme::LINE), StrokeKind::Inside);
        }

        match todo {
            Some(Do::Select(id)) => {
                if self.series.selected.as_ref() != Some(&id) {
                    self.series.season = None;
                }
                self.series.selected = Some(id);
            }
            Some(Do::Play(series, ep, from_start)) => self.play_episode(&series, &ep, from_start),
            Some(Do::ToggleFav(id)) => {
                self.library.toggle_fav_series(&id);
                self.library_changed();
            }
            Some(Do::Season(n)) => self.series.season = Some(n),
            Some(Do::Filter(f)) => {
                self.series.filter = f;
                self.series.scroll_top = true;
            }
            Some(Do::Sort) => self.series.sort = self.series.sort.next(),
            Some(Do::Trailer(code)) => open_trailer(ui.ctx(), &code),
            Some(Do::Download(series, ep)) => self.download_episode(&series, &ep),
            None => {}
        }
        spot
    }

    fn series_poster(&mut self, ui: &mut egui::Ui, pos: egui::Pos2, w: f32, s: &Series, selected: bool) -> Option<Do> {
        let rect = Rect::from_min_size(pos, Vec2::new(w, w * 1.5));
        let resp = ui.interact(rect, ui.id().with(("series", &s.id)), Sense::click());
        let tex = self.images.get(&s.cover, Size::Poster);
        let p = ui.painter();
        poster(p, rect, tex.as_ref(), &s.title);
        if now_secs() - s.last_modified < NEW_EP_SECS {
            theme::badge(p, rect.min + Vec2::new(8.0, 8.0), "NEW EP", theme::ACCENT, theme::BG, false);
        } else if self.library.is_fav_series(&s.id) {
            let r = Rect::from_center_size(pos2(rect.left() + 18.0, rect.top() + 18.0), Vec2::splat(16.0));
            icons::paint(p, r, Icon::StarFilled, theme::ACCENT);
        }
        if s.rating > 0.0 {
            theme::badge(p, pos2(rect.right() - 8.0, rect.top() + 8.0), &format!("★ {:.1}", s.rating), Color32::from_black_alpha(230), Color32::WHITE, true);
        }
        if selected || resp.hovered() {
            let line = if selected { theme::ACCENT } else { theme::LINE_STRONGER };
            p.rect_stroke(rect, 10, Stroke::new(2.0_f32, line), StrokeKind::Inside);
        }
        let t = theme::fit_text(p, &s.title, text::semibold(13.0), theme::TEXT, w, 1);
        p.galley(pos2(rect.left(), rect.bottom() + 8.0), t, theme::TEXT);
        let genre = s.genre.split(',').next().unwrap_or("").trim();
        let sub = [s.year.as_str(), genre].iter().filter(|x| !x.is_empty()).copied().collect::<Vec<_>>().join(" · ");
        let g = theme::fit_text(p, &sub, text::regular(12.0), theme::MUTED, w, 1);
        p.galley(pos2(rect.left(), rect.bottom() + 28.0), g, theme::MUTED);
        let fav = self.library.is_fav_series(&s.id);
        let mut todo = None;
        resp.context_menu(|ui| {
            let label = if fav { "Remove from favourites" } else { "Add to favourites" };
            if ui.button(label).clicked() {
                todo = Some(Do::ToggleFav(s.id.clone()));
                ui.close_menu();
            }
        });
        if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            return Some(Do::Select(s.id.clone()));
        }
        todo
    }

    /// What Resume plays: the last episode if unfinished, else the one after
    /// it, else the first. With its label.
    fn resume_target(&self, s: &Series, info: &SeriesInfo) -> Option<(Episode, String)> {
        let last = self.library.last_episode.get(&s.id).and_then(|id| info.episode(id));
        let (ep, verb) = match last {
            Some(ep) if self.library.get(&episode_key(&ep.id)).is_some_and(|p| p.finished()) => match info.next_after(&ep.id) {
                Some(next) => (next, "Play"),
                None => (ep, "Watch again"),
            },
            Some(ep) => (ep, "Resume"),
            None => (info.first()?, "Play"),
        };
        Some((ep.clone(), format!("{verb} S{} · E{}", ep.season, ep.num)))
    }

    /// The panel of series `s`. If one of its episodes is playing it plays
    /// in the artwork box, and `spot` is set to where.
    fn series_panel(&mut self, ui: &mut egui::Ui, rect: Rect, s: &Series, spot: &mut Option<VideoSpot>) -> Option<Do> {
        ui.painter().rect(rect, 16, theme::CARD, Stroke::new(1.0_f32, theme::LINE), StrokeKind::Inside);
        let inner = rect.shrink(18.0);
        let info = self.series_info.get(&s.id).cloned();
        let art = Rect::from_min_size(inner.min, Vec2::new(inner.width(), (inner.width() * 0.56).min(210.0)));
        let backdrop = if s.backdrop.is_empty() { &s.cover } else { &s.backdrop };
        let size = if s.backdrop.is_empty() { Size::Poster } else { Size::Backdrop };
        let tex = self.images.get(backdrop, size);
        let p = ui.painter().clone();
        let playing = match &self.now {
            Some(NowPlaying { media: Media::Episode { series, .. }, subtitle, title, .. }) if series == &s.id && self.is_playing() => {
                // "Show · S1 E3" -> "S1 E3 · Episode title".
                let code = title.rsplit(" · ").next().unwrap_or("").to_string();
                Some(format!("Now playing · {code} · {subtitle}"))
            }
            _ => None,
        };
        let mut y = art.bottom() + 14.0;
        if let Some(note) = &playing {
            *spot = self.mini_player(ui, art, 12);
            let title = theme::fit_text(&p, &s.title, text::bold(20.0), theme::TEXT, art.width(), 1);
            let th = title.size().y;
            p.galley(pos2(inner.left(), y), title, theme::TEXT);
            y += th + 4.0;
            let n = theme::fit_text(&p, note, text::regular(12.0), theme::ACCENT, art.width(), 1);
            p.galley(pos2(inner.left(), y), n, theme::ACCENT);
            y += 22.0;
        } else {
            match tex {
                Some(tex) => theme::image_cover(&p, art, &tex, 12),
                None => {
                    p.rect_filled(art, 12, theme::placeholder(&s.title));
                }
            }
            let shade = Rect::from_min_max(pos2(art.left(), art.center().y - 10.0), art.max);
            theme::fade(&p, shade, Color32::from_black_alpha(210));
            let title = theme::fit_text(&p, &s.title, text::bold(24.0), Color32::WHITE, art.width() - 32.0, 2);
            p.galley(pos2(art.left() + 16.0, art.bottom() - 14.0 - title.size().y), title, Color32::WHITE);
        }
        let mut meta: Vec<String> = Vec::new();
        if !s.year.is_empty() {
            meta.push(s.year.clone());
        }
        if let Some(g) = s.genre.split(',').next().map(str::trim).filter(|g| !g.is_empty()) {
            meta.push(g.to_string());
        }
        if let Some(info) = &info {
            let n = info.seasons.len();
            meta.push(if n == 1 { "1 season".into() } else { format!("{n} seasons") });
        }
        if s.rating > 0.0 {
            meta.push(format!("★ {:.1}", s.rating));
        }
        p.text(pos2(inner.left(), y), Align2::LEFT_TOP, meta.join("    "), text::regular(13.0), theme::MUTED);
        y += 24.0;
        let plot = theme::fit_text(&p, &s.plot, text::regular(13.0), Color32::from_gray(205), inner.width(), 3);
        let plot_h = plot.size().y;
        p.galley(pos2(inner.left(), y), plot, Color32::from_gray(205));
        y += plot_h + 14.0;

        let mut todo = None;
        let buttons = Rect::from_min_size(pos2(inner.left(), y), Vec2::new(inner.width(), 46.0));
        let mut row = child(ui, buttons, Layout::left_to_right(Align::Center));
        row.spacing_mut().item_spacing.x = 10.0;
        let target = info.as_ref().and_then(|i| self.resume_target(s, i));
        let has_trailer = !s.trailer.is_empty();
        let side = 46.0 + if has_trailer { 10.0 + 46.0 } else { 0.0 };
        let (label, enabled) = match (&target, &info) {
            (Some((_, label)), _) => (label.clone(), true),
            (None, Some(_)) => ("No episodes".to_string(), false),
            (None, None) => ("Loading episodes…".to_string(), false),
        };
        if theme::accent_button(&mut row, Some(Icon::Play), &label, 46.0, inner.width() - side - 10.0, enabled).clicked() {
            if let Some((ep, _)) = &target {
                todo = Some(Do::Play(s.id.clone(), ep.clone(), false));
            }
        }
        if has_trailer && theme::button(&mut row, Kind::Soft, Some(Icon::Film), "", None, 46.0, true).on_hover_text("Trailer").clicked() {
            todo = Some(Do::Trailer(s.trailer.clone()));
        }
        let (star_rect, _) = row.allocate_exact_size(Vec2::splat(46.0), Sense::hover());
        row.painter().rect_filled(star_rect, 10, theme::RAISED);
        if theme::star(&mut row, star_rect, self.library.is_fav_series(&s.id), egui::Id::new(("series_star", &s.id))).clicked() {
            todo = Some(Do::ToggleFav(s.id.clone()));
        }
        y += 46.0 + 14.0;
        ui.painter().hline(inner.x_range(), y, Stroke::new(1.0_f32, theme::LINE));
        y += 14.0;

        let Some(info) = info else {
            let r = Rect::from_min_max(pos2(inner.left(), y), inner.max);
            ui.put(Rect::from_center_size(pos2(r.center().x, r.top() + 30.0), Vec2::splat(22.0)), egui::Spinner::new());
            return todo;
        };
        if info.seasons.is_empty() {
            return todo;
        }
        // The season shown: picked, else the one being watched, else the first.
        let current = target.as_ref().map(|(e, _)| e.season);
        let season = self
            .series
            .season
            .filter(|n| info.seasons.iter().any(|(s, _)| s == n))
            .or(current)
            .unwrap_or(info.seasons[0].0);
        let seasons_rect = Rect::from_min_max(pos2(inner.left(), y), pos2(inner.right(), inner.bottom()));
        let mut seasons_ui = child(ui, seasons_rect, Layout::left_to_right(Align::Min).with_main_wrap(true));
        seasons_ui.spacing_mut().item_spacing = Vec2::splat(8.0);
        for (n, _) in &info.seasons {
            let label = if *n == 0 { "Specials".to_string() } else { format!("Season {n}") };
            if theme::chip(&mut seasons_ui, &label, *n == season).clicked() {
                todo = Some(Do::Season(*n));
            }
        }
        y = seasons_ui.min_rect().bottom() + 12.0;

        let episodes = info.seasons.iter().find(|(n, _)| *n == season).map(|(_, e)| e.clone()).unwrap_or_default();
        let list = Rect::from_min_max(pos2(inner.left() - 8.0, y), pos2(inner.right() + 8.0, inner.bottom()));
        let mut list_ui = child(ui, list, Layout::top_down(Align::Min));
        list_ui.set_clip_rect(list.intersect(ui.clip_rect()));
        let watching = target.as_ref().map(|(e, _)| e.id.clone());
        egui::ScrollArea::vertical().id_salt(("episodes", &s.id, season)).auto_shrink([false, false]).show_rows(
            &mut list_ui,
            EPISODE_ROW,
            episodes.len(),
            |ui, range| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for ep in &episodes[range] {
                    if let Some(t) = self.episode_row(ui, s, ep, watching.as_deref() == Some(ep.id.as_str())) {
                        todo = Some(t);
                    }
                }
            },
        );
        todo
    }

    fn episode_row(&mut self, ui: &mut egui::Ui, s: &Series, ep: &Episode, current: bool) -> Option<Do> {
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), EPISODE_ROW), Sense::click());
        let tex = self.images.get(&ep.image, Size::Poster);
        let p = ui.painter();
        if current {
            p.rect_filled(rect.shrink2(Vec2::new(0.0, 2.0)), 10, theme::ACCENT_SOFT);
        } else if resp.hovered() {
            p.rect_filled(rect.shrink2(Vec2::new(0.0, 2.0)), 10, theme::RAISED);
        }
        let thumb = Rect::from_min_size(pos2(rect.left() + 8.0, rect.top() + 10.0), Vec2::new(72.0, 44.0));
        match tex {
            Some(tex) => theme::image_cover(p, thumb, &tex, 8),
            None => {
                p.rect_filled(thumb, 8, theme::placeholder(&s.title));
            }
        }
        if ep.image.is_empty() || resp.hovered() || current {
            p.rect_filled(thumb, 8, Color32::from_black_alpha(if ep.image.is_empty() { 0 } else { 120 }));
            p.text(thumb.center(), Align2::CENTER_CENTER, format!("E{}", ep.num), text::bold(13.0), Color32::WHITE);
        }
        let x = thumb.right() + 12.0;
        let play_x = rect.right() - 30.0;
        let dl_rect = Rect::from_center_size(pos2(play_x - 40.0, rect.center().y), Vec2::splat(36.0));
        let t = theme::fit_text(p, &ep.title, text::semibold(13.0), theme::TEXT, dl_rect.left() - x - 8.0, 1);
        p.galley(pos2(x, rect.top() + 12.0), t, theme::TEXT);
        let progress = self.library.get(&episode_key(&ep.id)).cloned();
        let dur = if ep.duration_secs > 0 { format_minutes(ep.duration_secs as f64) } else { String::new() };
        let dg = p.layout_no_wrap(dur, text::regular(12.0), theme::MUTED);
        let dw = dg.size().x;
        p.galley(pos2(x, rect.top() + 34.0), dg, theme::MUTED);
        let bar = Rect::from_min_size(pos2(x + dw + 10.0, rect.top() + 41.0), Vec2::new((dl_rect.left() - x - dw - 18.0).max(10.0), 3.0));
        theme::progress_bar(p, bar, progress.as_ref().map_or(0.0, |p| if p.finished() { 1.0 } else { p.fraction() }));
        let color = if current || resp.hovered() { theme::ACCENT } else { theme::MUTED };
        icons::paint(p, Rect::from_center_size(pos2(play_x, rect.center().y), Vec2::splat(13.0)), Icon::Play, color);
        let resp = if ep.plot.is_empty() { resp } else { resp.on_hover_text(&ep.plot) };
        let mut todo = None;
        if self.download_button(ui, dl_rect, &episode_key(&ep.id), false) {
            todo = Some(Do::Download(s.id.clone(), ep.clone()));
        }
        resp.context_menu(|ui| {
            if ui.button("Play").clicked() {
                todo = Some(Do::Play(s.id.clone(), ep.clone(), false));
                ui.close_menu();
            }
            if ui.button("Play from the start").clicked() {
                todo = Some(Do::Play(s.id.clone(), ep.clone(), true));
                ui.close_menu();
            }
        });
        if todo.is_none() && resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            return Some(Do::Play(s.id.clone(), ep.clone(), false));
        }
        todo
    }
}
