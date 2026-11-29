//! The Series tab, laid out like Movies: a sliding banner with the picked
//! series and those with new episodes (Resume, trailer, favourite), its
//! seasons with their episodes in a row that slides sideways, then all
//! series as posters with category chips and sorting.

use super::banner::{self, NEW_SECS};
use super::movies::{chip_entries, chips_row, fade_left, open_trailer, poster, HERO_HEIGHT, POSTER_GAP};
use super::{child, format_minutes, section_title, GAP};
use crate::epg::now_secs;
use crate::icons::{self, Icon};
use crate::images::Size;
use crate::library::episode_key;
use crate::theme::{self, Kind};
use crate::xtream::{Episode, Series, SeriesInfo};
use crate::{text, App, Filter, ListCache, Media, NowPlaying, Tab, VideoSpot, VodSort};
use eframe::egui::{self, pos2, Align, Align2, Color32, Layout, Rect, Sense, Stroke, StrokeKind, Vec2};

const POSTER_MIN_W: f32 = 150.0;
const POSTER_TEXT: f32 = 50.0;
const CHIPS_HEIGHT: f32 = 36.0;
/// An episode card: its width, and the text under the picture.
const EPISODE_W: f32 = 250.0;
const EPISODE_TEXT: f32 = 58.0;
/// "NEW EP" when the series changed this recently.
const NEW_EP_SECS: i64 = NEW_SECS;

enum Do {
    Select(String),
    Play(String, Episode, bool),
    ToggleFav(String),
    Season(u32),
    Filter(Filter),
    Sort,
    Trailer(String),
    Download(String, Episode),
    /// Resume series `.0` at episode `.1` (Continue watching).
    Continue(String, String),
    /// Take series `.0` out of Continue watching.
    Forget(String),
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

    /// The banner's series: the picked one, then those with new episodes.
    fn refresh_series_banner(&mut self) {
        let Some(cat) = &self.catalog else { return };
        let key = format!("{:?}|{}", self.series.selected, self.data_gen);
        if self.series.banner_list.key == key {
            return;
        }
        let times: Vec<i64> = cat.series.iter().map(|s| s.last_modified).collect();
        let picked = self.series.selected.as_ref().and_then(|id| cat.series_index.get(id).copied());
        self.series.banner_list = ListCache { key, items: banner::banner_items(picked, &times) };
    }

    /// Returns where the video goes when the series in the banner is playing.
    pub(crate) fn series_page(&mut self, ui: &mut egui::Ui) -> Option<VideoSpot> {
        self.refresh_series_list();
        self.refresh_series_banner();
        let cat = self.catalog.as_ref()?;
        let full = ui.available_rect_before_wrap();
        let w = full.width();
        let items = self.series.list.items.clone();
        let searching = !self.search[Tab::Series as usize].trim().is_empty();
        let entries = chip_entries(&cat.series_categories, self.library.fav_series.len());
        let pages = self.series.banner_list.items.clone();
        if self.series.banner >= pages.len() {
            self.series.banner = 0;
        }
        // The banner's series: its seasons and episodes are shown under it.
        let shown = if searching { None } else { pages.get(self.series.banner).map(|&i| cat.series[i].clone()) };
        let info = shown.as_ref().and_then(|s| self.series_info.get(&s.id).cloned());

        let cols = (((w + POSTER_GAP) / (POSTER_MIN_W + POSTER_GAP)).floor() as usize).max(2);
        let poster_w = (w - POSTER_GAP * (cols as f32 - 1.0)) / cols as f32;
        let row_h = poster_w * 1.5 + POSTER_TEXT + POSTER_GAP;
        let hero_h = if shown.is_some() { HERO_HEIGHT + GAP + 10.0 } else { 0.0 };
        let card_h = EPISODE_W * 9.0 / 16.0 + EPISODE_TEXT;
        let episodes_h = match (&shown, &info) {
            (None, _) => 0.0,
            (Some(_), Some(i)) if !i.seasons.is_empty() => 34.0 + CHIPS_HEIGHT + 14.0 + card_h + GAP + 6.0,
            (Some(_), Some(_)) => 0.0,
            (Some(_), None) => 34.0 + 50.0 + GAP,
        };
        // Continue watching: series with an unfinished episode (four at most).
        let continuing: Vec<(String, String, crate::library::Progress)> = if searching {
            Vec::new()
        } else {
            self.library.continue_series().into_iter().take(4).map(|(s, e, p)| (s.to_string(), e.to_string(), p.clone())).collect()
        };
        let cw_tile_w = (w - POSTER_GAP * 3.0) / 4.0;
        let cw_h = if continuing.is_empty() { 0.0 } else { 34.0 + cw_tile_w * 9.0 / 16.0 + 36.0 + GAP };
        let grid_top = hero_h + episodes_h + cw_h + 44.0 + if searching { 0.0 } else { CHIPS_HEIGHT + 18.0 };
        let rows = items.len().div_ceil(cols);
        let total = grid_top + rows as f32 * row_h + 10.0;

        let mut todo = None;
        let mut spot = None;
        let mut scroll = egui::ScrollArea::vertical().id_salt("series_page").auto_shrink([false, false]);
        if std::mem::take(&mut self.series.scroll_top) {
            scroll = scroll.vertical_scroll_offset(0.0);
        }
        let mut page_ui = child(ui, full, Layout::top_down(Align::Min));
        scroll.show_viewport(&mut page_ui, |ui, view| {
            ui.allocate_exact_size(Vec2::new(w, total), Sense::hover());
            let origin = ui.min_rect().min;
            let mut y = 0.0;
            if let Some(s) = &shown {
                let r = Rect::from_min_size(origin, Vec2::new(w, HERO_HEIGHT));
                if view.top() < HERO_HEIGHT {
                    let id = egui::Id::new("series_banner");
                    let mut page = self.series.banner;
                    banner::drag(ui, r, id, pages.len(), &mut page);
                    let (mut hero_ui, hero_rect) = banner::content_ui(ui, r, id);
                    if let Some(t) = self.series_hero(&mut hero_ui, hero_rect, s, info.as_ref(), &mut spot) {
                        todo = Some(t);
                    }
                    banner::controls(ui, r, id, pages.len(), &mut page);
                    if page != self.series.banner {
                        self.series.banner = page;
                        self.series.season = None;
                    }
                }
                y += hero_h;
                if episodes_h > 0.0 {
                    let block = Rect::from_min_size(origin + Vec2::new(0.0, y), Vec2::new(w, episodes_h - GAP));
                    if view.intersects(block.translate(-origin.to_vec2())) {
                        if let Some(t) = self.seasons_block(ui, block, s, info.as_ref()) {
                            todo = Some(t);
                        }
                    }
                    y += episodes_h;
                }
            }

            if cw_h > 0.0 {
                section_title(ui, origin + Vec2::new(0.0, y), "Continue watching", None);
                let ty = y + 34.0;
                for (k, (series, ep, prog)) in continuing.iter().enumerate() {
                    let r = Rect::from_min_size(origin + Vec2::new(k as f32 * (cw_tile_w + POSTER_GAP), ty), Vec2::new(cw_tile_w, cw_tile_w * 9.0 / 16.0));
                    if let Some(t) = self.series_continue_tile(ui, r, series, ep, prog) {
                        todo = Some(t);
                    }
                }
                y += cw_h;
            }

            // "Series", count, sort, chips.
            let title = if searching { "Results" } else { "All series" };
            section_title(ui, origin + Vec2::new(0.0, y + 4.0), title, Some(items.len()));
            let sort_rect = Rect::from_min_size(origin + Vec2::new(w - 240.0, y), Vec2::new(240.0, 38.0));
            let mut sort_ui = child(ui, sort_rect, Layout::right_to_left(Align::Center));
            let label = format!("Sort: {}", if self.series.sort == VodSort::Added { "Recently updated" } else { self.series.sort.label() });
            if theme::button(&mut sort_ui, Kind::Outline, Some(Icon::Sort), &label, None, 38.0, true).clicked() {
                todo = Some(Do::Sort);
            }
            y += 44.0;
            if !searching {
                let chips = Rect::from_min_size(origin + Vec2::new(0.0, y), Vec2::new(w, CHIPS_HEIGHT + 4.0));
                if let Some(f) = chips_row(ui, chips, &entries, &self.series.filter, "series_chips") {
                    todo = Some(Do::Filter(f));
                }
            }

            // Only the rows in view.
            let first = ((view.top() - grid_top).max(0.0) / row_h).floor() as usize;
            let last = (((view.bottom() - grid_top) / row_h).ceil().max(0.0) as usize + 1).min(rows);
            for row in first..last {
                for col in 0..cols {
                    let Some(&i) = items.get(row * cols + col) else { break };
                    let s = self.catalog.as_ref().unwrap().series[i].clone();
                    let selected = shown.as_ref().is_some_and(|x| x.id == s.id);
                    let pos = origin + Vec2::new(col as f32 * (poster_w + POSTER_GAP), grid_top + row as f32 * row_h);
                    if let Some(t) = self.series_poster(ui, pos, poster_w, &s, selected) {
                        todo = Some(t);
                    }
                }
            }
            if items.is_empty() {
                let r = Rect::from_min_size(origin + Vec2::new(0.0, grid_top), Vec2::new(w, 120.0));
                let msg = if self.series.filter == Filter::Favourites && !searching { "No favourite series yet. Press ☆ on a series to add it." } else { "No series here." };
                super::message(ui, r, msg);
            }
        });

        match todo {
            Some(Do::Select(id)) => {
                // Picked from the search results: close the search so the banner shows it.
                if searching {
                    self.close_search();
                }
                // The banner turns to the picked series (it goes first).
                if self.series.selected.as_ref() != Some(&id) {
                    self.series.season = None;
                }
                self.series.selected = Some(id);
                self.series.banner = 0;
                self.series.scroll_top = true;
            }
            Some(Do::Play(series, ep, from_start)) => self.play_episode(&series, &ep, from_start),
            Some(Do::ToggleFav(id)) => {
                self.library.toggle_fav_series(&id);
                self.library_changed();
            }
            Some(Do::Season(n)) => {
                let from_right = self.series.season.is_none_or(|old| n > old);
                banner::start_slide(ui.ctx(), egui::Id::new("episodes_row"), from_right);
                self.series.season = Some(n);
            }
            Some(Do::Filter(f)) => {
                self.series.filter = f;
            }
            Some(Do::Sort) => self.series.sort = self.series.sort.next(),
            Some(Do::Trailer(code)) => open_trailer(ui.ctx(), &code),
            Some(Do::Download(series, ep)) => self.download_episode(&series, &ep),
            Some(Do::Continue(series, ep_id)) => {
                // Plays it once the series' episodes are known; until then the
                // banner shows the series (its Resume button plays it).
                let ep = self.series_info.get(&series).and_then(|i| i.episode(&ep_id)).cloned();
                match ep {
                    Some(ep) => self.play_episode(&series, &ep, false),
                    None => {
                        self.series.selected = Some(series);
                        self.series.banner = 0;
                        self.series.season = None;
                        self.series.scroll_top = true;
                    }
                }
            }
            Some(Do::Forget(series)) => {
                self.library.last_episode.remove(&series);
                self.library_changed();
            }
            None => {}
        }
        spot
    }

    /// A Continue watching tile: the series' picture, "Show · S1 E3", time
    /// left, progress and ✕. Click it to see the series (banner, seasons and
    /// episodes); ▶ carries on watching.
    fn series_continue_tile(&mut self, ui: &mut egui::Ui, rect: Rect, series: &str, ep: &str, prog: &crate::library::Progress) -> Option<Do> {
        // Asks for the episodes now, so a click can play straight away.
        let _ = self.series_info.get(&series.to_string());
        let resp = ui.interact(rect, ui.id().with(("scw", series)), Sense::click());
        let remove = super::remove_button(ui, rect, ui.id().with(("scw_remove", series)));
        let play_rect = Rect::from_center_size(rect.center(), Vec2::splat(52.0));
        let play = ui
            .interact(play_rect, ui.id().with(("scw_play", series)), Sense::click())
            .on_hover_text("Resume")
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        let tex = self.images.get(&prog.image, if prog.image.contains("w1280") { Size::Backdrop } else { Size::Poster });
        let p = ui.painter();
        match tex {
            Some(tex) => theme::image_cover(p, rect, &tex, 10),
            None => {
                p.rect_filled(rect, 10, theme::placeholder(&prog.title));
            }
        }
        if resp.hovered() {
            p.rect_stroke(rect, 10, Stroke::new(2.0_f32, theme::ACCENT), StrokeKind::Inside);
        }
        let fill = if play.hovered() { theme::ACCENT_HOVER } else { theme::ACCENT };
        p.circle_filled(rect.center(), 25.0, fill);
        icons::paint(p, Rect::from_center_size(rect.center() + Vec2::new(1.5, 0.0), Vec2::splat(15.0)), Icon::Play, theme::BG);
        let bar = Rect::from_min_size(pos2(rect.left(), rect.bottom() - 4.0), Vec2::new(rect.width(), 4.0));
        theme::progress_bar(p, bar, prog.fraction());
        let left = format!("{} left", format_minutes(prog.dur - prog.pos));
        let lg = p.layout_no_wrap(left, text::regular(12.0), theme::MUTED);
        let title = theme::fit_text(p, &prog.title, text::semibold(13.0), theme::TEXT, rect.width() - lg.size().x - 12.0, 1);
        p.galley(pos2(rect.left(), rect.bottom() + 10.0), title, theme::TEXT);
        p.galley(pos2(rect.right() - lg.size().x, rect.bottom() + 11.0), lg, theme::MUTED);
        super::paint_remove_button(ui, rect, &remove);
        let mut todo = None;
        resp.context_menu(|ui| {
            if ui.button("Resume").clicked() {
                todo = Some(Do::Continue(series.to_string(), ep.to_string()));
                ui.close_menu();
            }
            if ui.button("Episodes and details").clicked() {
                todo = Some(Do::Select(series.to_string()));
                ui.close_menu();
            }
            if ui.button("Remove from Continue watching").clicked() {
                todo = Some(Do::Forget(series.to_string()));
                ui.close_menu();
            }
        });
        if remove.clicked() {
            return Some(Do::Forget(series.to_string()));
        }
        if play.clicked() {
            return Some(Do::Continue(series.to_string(), ep.to_string()));
        }
        if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            return Some(Do::Select(series.to_string()));
        }
        todo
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

    /// The banner for series `s`: details and buttons on the left, its
    /// picture on the right (or the video, when one of its episodes plays).
    fn series_hero(&mut self, ui: &mut egui::Ui, rect: Rect, s: &Series, info: Option<&SeriesInfo>, spot: &mut Option<VideoSpot>) -> Option<Do> {
        let p = ui.painter().clone();
        let bg = Color32::from_rgb(0x18, 0x14, 0x1C);
        p.rect(rect, 16, bg, Stroke::new(1.0_f32, theme::LINE), StrokeKind::Inside);
        let split = rect.left() + rect.width() * 0.54;
        let art = Rect::from_min_max(pos2(split, rect.top()), rect.max);
        let playing = match &self.now {
            Some(NowPlaying { media: Media::Episode { series, .. }, subtitle, title, .. }) if series == &s.id && self.is_playing() => {
                // "Show · S1 E3" -> "S1 E3 · Episode title".
                let code = title.rsplit(" · ").next().unwrap_or("").to_string();
                Some(format!("Now playing · {code} · {subtitle}"))
            }
            _ => None,
        };
        if playing.is_some() {
            let video = art.shrink(14.0);
            *spot = self.mini_player(ui, video, 12);
        } else {
            let backdrop = if s.backdrop.is_empty() { &s.cover } else { &s.backdrop };
            let size = if s.backdrop.is_empty() { Size::Poster } else { Size::Backdrop };
            let radius = egui::CornerRadius { nw: 0, sw: 0, ne: 16, se: 16 };
            match self.images.get(backdrop, size) {
                Some(tex) => {
                    theme::image_cover(&p, art.shrink(1.0), &tex, radius);
                    fade_left(&p, Rect::from_min_size(art.min, Vec2::new(90.0, art.height())), bg);
                }
                None => {
                    p.rect_filled(art.shrink(1.0), radius, theme::placeholder(&s.title));
                }
            }
        }

        let left = Rect::from_min_max(rect.min + Vec2::new(40.0, 40.0), pos2(split - 30.0, rect.bottom() - 36.0));
        let mut y = left.top();
        if now_secs() - s.last_modified < NEW_EP_SECS {
            let b = theme::badge(&p, pos2(left.left(), y), "New episodes this week", theme::ACCENT_SOFT, theme::ACCENT, false);
            y = b.bottom() + 12.0;
        }
        let title = theme::fit_text(&p, &s.title, text::bold(40.0), theme::TEXT, left.width(), 2);
        let th = title.size().y;
        p.galley(pos2(left.left(), y), title, theme::TEXT);
        y += th + 10.0;
        let mut meta: Vec<String> = Vec::new();
        if !s.year.is_empty() {
            meta.push(s.year.clone());
        }
        if let Some(g) = s.genre.split(',').next().map(str::trim).filter(|g| !g.is_empty()) {
            meta.push(g.to_string());
        }
        if let Some(info) = info {
            let n = info.seasons.len();
            meta.push(if n == 1 { "1 season".into() } else { format!("{n} seasons") });
        }
        if s.rating > 0.0 {
            meta.push(format!("★ {:.1}", s.rating));
        }
        let mg = theme::fit_text(&p, &meta.join("   "), text::regular(13.0), theme::MUTED, left.width(), 1);
        p.galley(pos2(left.left(), y), mg, theme::MUTED);
        y += 30.0;
        if let Some(note) = &playing {
            let n = theme::fit_text(&p, note, text::semibold(13.0), theme::ACCENT, left.width(), 1);
            p.galley(pos2(left.left(), y), n, theme::ACCENT);
            y += 26.0;
        }
        let plot = theme::fit_text(&p, &s.plot, text::regular(14.0), Color32::from_gray(205), left.width(), 3);
        p.galley(pos2(left.left(), y), plot, Color32::from_gray(205));

        let mut todo = None;
        let buttons = Rect::from_min_size(pos2(left.left(), left.bottom() - 48.0), Vec2::new(left.width(), 48.0));
        let mut row = child(ui, buttons, Layout::left_to_right(Align::Center));
        row.spacing_mut().item_spacing.x = 10.0;
        let target = info.and_then(|i| self.resume_target(s, i));
        let (label, enabled) = match (&target, info) {
            (Some((_, label)), _) => (label.clone(), true),
            (None, Some(_)) => ("No episodes".to_string(), false),
            (None, None) => ("Loading episodes…".to_string(), false),
        };
        if theme::accent_button(&mut row, Some(Icon::Play), &label, 48.0, 150.0, enabled).clicked() {
            if let Some((ep, _)) = &target {
                todo = Some(Do::Play(s.id.clone(), ep.clone(), false));
            }
        }
        if !s.trailer.is_empty() && theme::button(&mut row, Kind::Soft, None, "Trailer", None, 48.0, true).clicked() {
            todo = Some(Do::Trailer(s.trailer.clone()));
        }
        let (star_rect, _) = row.allocate_exact_size(Vec2::splat(48.0), Sense::hover());
        row.painter().rect_filled(star_rect, 10, theme::RAISED);
        if theme::star(&mut row, star_rect, self.library.is_fav_series(&s.id), egui::Id::new(("series_star", &s.id))).clicked() {
            todo = Some(Do::ToggleFav(s.id.clone()));
        }
        todo
    }

    /// Under the banner: the season chips and that season's episodes in a
    /// row that scrolls (and slides in) sideways.
    fn seasons_block(&mut self, ui: &mut egui::Ui, rect: Rect, s: &Series, info: Option<&SeriesInfo>) -> Option<Do> {
        let Some(info) = info else {
            section_title(ui, rect.min, "Episodes", None);
            ui.put(Rect::from_center_size(pos2(rect.left() + 20.0, rect.top() + 60.0), Vec2::splat(22.0)), egui::Spinner::new());
            return None;
        };
        let target = self.resume_target(s, info);
        // The season shown: picked, else the one being watched, else the first.
        let current = target.as_ref().map(|(e, _)| e.season);
        let season = self
            .series
            .season
            .filter(|n| info.seasons.iter().any(|(s, _)| s == n))
            .or(current)
            .unwrap_or(info.seasons[0].0);
        let mut todo = None;
        let episodes = info.seasons.iter().find(|(n, _)| *n == season).map(|(_, e)| e.clone()).unwrap_or_default();
        section_title(ui, rect.min, "Episodes", Some(episodes.len()));

        // Season chips.
        let chips = Rect::from_min_size(rect.min + Vec2::new(0.0, 34.0), Vec2::new(rect.width(), CHIPS_HEIGHT + 4.0));
        let mut chips_ui = child(ui, chips, Layout::left_to_right(Align::Min));
        chips_ui.set_clip_rect(chips.intersect(ui.clip_rect()));
        egui::ScrollArea::horizontal()
            .id_salt(("season_chips", &s.id))
            .auto_shrink([false, true])
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
            .show(&mut chips_ui, |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                ui.horizontal_top(|ui| {
                    for (n, _) in &info.seasons {
                        let label = if *n == 0 { "Specials".to_string() } else { format!("Season {n}") };
                        if theme::chip(ui, &label, *n == season).clicked() && *n != season {
                            todo = Some(Do::Season(*n));
                        }
                    }
                });
            });

        // The episodes, sideways. The wheel scrolls them while over them.
        let card_h = EPISODE_W * 9.0 / 16.0 + EPISODE_TEXT;
        let row = Rect::from_min_size(rect.min + Vec2::new(0.0, 34.0 + CHIPS_HEIGHT + 14.0), Vec2::new(rect.width(), card_h + 6.0));
        let slide_id = egui::Id::new("episodes_row");
        let off = banner::slide_offset(ui.ctx(), slide_id, rect.width());
        let mut row_ui = child(ui, row.translate(Vec2::new(off, 0.0)), Layout::left_to_right(Align::Min));
        row_ui.set_clip_rect(row.intersect(ui.clip_rect()));
        let mut area = egui::ScrollArea::horizontal()
            .id_salt(("episodes", &s.id, season))
            .auto_shrink([false, true])
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded);
        if ui.rect_contains_pointer(row) {
            let wheel = ui.ctx().input_mut(|i| {
                let wheel = i.raw_scroll_delta.y + i.raw_scroll_delta.x;
                i.raw_scroll_delta = Vec2::ZERO;
                i.smooth_scroll_delta = Vec2::ZERO;
                wheel
            });
            if wheel != 0.0 {
                let key = egui::Id::new(("episodes_offset", &s.id, season));
                let o: f32 = ui.ctx().data(|d| d.get_temp(key)).unwrap_or(0.0);
                area = area.horizontal_scroll_offset((o - wheel).max(0.0));
            }
        }
        let watching = target.as_ref().map(|(e, _)| e.id.clone());
        let out = area.show(&mut row_ui, |ui| {
            ui.spacing_mut().item_spacing.x = POSTER_GAP;
            ui.horizontal_top(|ui| {
                for ep in &episodes {
                    if let Some(t) = self.episode_card(ui, s, ep, watching.as_deref() == Some(ep.id.as_str())) {
                        todo = Some(t);
                    }
                }
            });
        });
        let key = egui::Id::new(("episodes_offset", &s.id, season));
        ui.ctx().data_mut(|d| d.insert_temp(key, out.state.offset.x));
        todo
    }

    /// One episode: its picture (or "E3"), progress, title, length and the
    /// download button. Click to play.
    fn episode_card(&mut self, ui: &mut egui::Ui, s: &Series, ep: &Episode, current: bool) -> Option<Do> {
        let thumb_h = EPISODE_W * 9.0 / 16.0;
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(EPISODE_W, thumb_h + EPISODE_TEXT), Sense::click());
        let thumb = Rect::from_min_size(rect.min, Vec2::new(EPISODE_W, thumb_h));
        let tex = self.images.get(&ep.image, Size::Poster);
        let p = ui.painter();
        match tex {
            Some(tex) => theme::image_cover(p, thumb, &tex, 10),
            None => {
                p.rect_filled(thumb, 10, theme::placeholder(&s.title));
            }
        }
        if ep.image.is_empty() || resp.hovered() || current {
            p.rect_filled(thumb, 10, Color32::from_black_alpha(if ep.image.is_empty() { 0 } else { 110 }));
        }
        if resp.hovered() || current {
            p.circle_filled(thumb.center(), 22.0, if current { theme::ACCENT } else { Color32::from_black_alpha(200) });
            let color = if current { theme::BG } else { Color32::WHITE };
            icons::paint(p, Rect::from_center_size(thumb.center() + Vec2::new(1.5, 0.0), Vec2::splat(14.0)), Icon::Play, color);
        }
        if current {
            p.rect_stroke(thumb, 10, Stroke::new(2.0_f32, theme::ACCENT), StrokeKind::Inside);
        }
        theme::badge(p, thumb.min + Vec2::new(8.0, 8.0), &format!("E{}", ep.num), Color32::from_black_alpha(210), Color32::WHITE, false);
        if let Some(pr) = self.library.get(&episode_key(&ep.id)).filter(|p| p.pos > 0.0) {
            let bar = Rect::from_min_size(pos2(thumb.left() + 8.0, thumb.bottom() - 9.0), Vec2::new(thumb.width() - 16.0, 3.0));
            theme::progress_bar(p, bar, if pr.finished() { 1.0 } else { pr.fraction() });
        }
        let dl_rect = Rect::from_min_size(pos2(rect.right() - 36.0, thumb.bottom() + 8.0), Vec2::splat(36.0));
        let t = theme::fit_text(p, &ep.title, text::semibold(13.0), if current { theme::ACCENT } else { theme::TEXT }, EPISODE_W - 44.0, 1);
        p.galley(pos2(rect.left(), thumb.bottom() + 10.0), t, theme::TEXT);
        let dur = if ep.duration_secs > 0 { format_minutes(ep.duration_secs as f64) } else { String::new() };
        p.text(pos2(rect.left(), thumb.bottom() + 32.0), Align2::LEFT_TOP, dur, text::regular(12.0), theme::MUTED);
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
