//! The Movies tab: a sliding banner with the picked movie and those new this
//! week, Continue watching, then all movies as posters with category chips
//! and sorting.

use super::banner::{self, NEW_SECS};
use super::{child, format_minutes, section_title, GAP};
use crate::epg::now_secs;
use crate::icons::Icon;
use crate::images::Size;
use crate::library::movie_key;
use crate::theme::{self, Kind};
use crate::xtream::Movie;
use crate::{text, App, Filter, ListCache, Media, NowPlaying, Tab, VideoSpot, VodSort};
use eframe::egui::{self, pos2, Align, Align2, Color32, Layout, Rect, Sense, Stroke, StrokeKind, Vec2};

pub const HERO_HEIGHT: f32 = 360.0;
/// Posters: smallest width, gap, and the text under them.
pub const POSTER_MIN_W: f32 = 158.0;
pub const POSTER_GAP: f32 = 16.0;
pub const POSTER_TEXT: f32 = 52.0;
const CHIPS_HEIGHT: f32 = 36.0;

enum Do {
    Select(String),
    Play(String, bool),
    ToggleFav(String),
    Trailer(String),
    Forget(String),
    Filter(Filter),
    Sort,
    Download(String),
}

impl App {
    /// The movie after (`step` = 1) or before (-1) the one playing (id and
    /// title), in the Movies tab's current order; the first one if the
    /// playing movie isn't in it.
    pub(crate) fn step_movie(&mut self, step: isize) -> Option<(String, String)> {
        let Some(NowPlaying { media: Media::Movie { id }, .. }) = &self.now else { return None };
        let id = id.clone();
        self.refresh_movie_list();
        let cat = self.catalog.as_ref()?;
        let items = &self.movies.list.items;
        let next = match items.iter().position(|&i| cat.movies[i].id == id) {
            Some(pos) => *items.get(pos.checked_add_signed(step)?)?,
            None => *items.first()?,
        };
        let m = &cat.movies[next];
        (m.id != id).then(|| (m.id.clone(), m.title.clone()))
    }

    fn refresh_movie_list(&mut self) {
        let Some(cat) = &self.catalog else {
            self.movies.list = Default::default();
            return;
        };
        let search = self.search[Tab::Movies as usize].trim().to_lowercase();
        let key = format!("{:?}|{search}|{:?}|{}", self.movies.filter, self.movies.sort, self.data_gen);
        if self.movies.list.key == key {
            return;
        }
        let mut items: Vec<usize> = if !search.is_empty() {
            (0..cat.movies.len()).filter(|&i| cat.movies[i].name_lc.contains(&search)).collect()
        } else {
            match &self.movies.filter {
                Filter::All => (0..cat.movies.len()).collect(),
                Filter::Favourites => self.library.fav_movies.iter().filter_map(|id| cat.movie_index.get(id).copied()).collect(),
                Filter::Category(id) => (0..cat.movies.len()).filter(|&i| &cat.movies[i].category_id == id).collect(),
            }
        };
        let m = &cat.movies;
        match self.movies.sort {
            VodSort::Added => items.sort_by_key(|&i| std::cmp::Reverse(m[i].added)),
            VodSort::Name => items.sort_by_cached_key(|&i| m[i].title.to_lowercase()),
            VodSort::Rating => items.sort_by(|&a, &b| m[b].rating.total_cmp(&m[a].rating)),
            VodSort::Year => items.sort_by(|&a, &b| m[b].year.cmp(&m[a].year).then(m[b].added.cmp(&m[a].added))),
        }
        self.movies.list = ListCache { key, items };
    }

    /// The banner's movies: the picked one, then those new this week.
    fn refresh_movie_banner(&mut self) {
        let Some(cat) = &self.catalog else { return };
        let key = format!("{:?}|{}", self.movies.selected, self.data_gen);
        if self.movies.banner_list.key == key {
            return;
        }
        let times: Vec<i64> = cat.movies.iter().map(|m| m.added).collect();
        let picked = self.movies.selected.as_ref().and_then(|id| cat.movie_index.get(id).copied());
        self.movies.banner_list = ListCache { key, items: banner::banner_items(picked, &times) };
    }

    /// Returns where the video goes when the movie playing is shown in
    /// Continue watching.
    pub(crate) fn movies_page(&mut self, ui: &mut egui::Ui) -> Option<VideoSpot> {
        self.refresh_movie_list();
        self.refresh_movie_banner();
        let playing = match &self.now {
            Some(NowPlaying { media: Media::Movie { id }, .. }) if self.is_playing() => Some(id.clone()),
            _ => None,
        };
        let cat = self.catalog.as_ref()?;
        let full = ui.available_rect_before_wrap();
        let w = full.width();
        let searching = !self.search[Tab::Movies as usize].trim().is_empty();
        let items = self.movies.list.items.clone();

        // The banner: the picked movie and those new this week, one at a time.
        let pages = self.movies.banner_list.items.clone();
        if self.movies.banner >= pages.len() {
            self.movies.banner = 0;
        }
        let hero = pages.get(self.movies.banner).map(|&i| cat.movies[i].clone());
        // The movie playing comes first and plays in its tile.
        let mut continuing: Vec<(String, crate::library::Progress)> = Vec::new();
        if let (Some(id), Some(now)) = (&playing, &self.now) {
            let prog = self.library.get(&movie_key(id)).cloned().unwrap_or_default();
            continuing.push((id.clone(), crate::library::Progress { title: now.title.clone(), ..prog }));
        }
        continuing.extend(
            self.library
                .continue_movies()
                .into_iter()
                .filter(|(id, _)| playing.as_deref() != Some(*id))
                .map(|(id, p)| (id.to_string(), p.clone())),
        );
        continuing.truncate(4);

        let cols = (((w + POSTER_GAP) / (POSTER_MIN_W + POSTER_GAP)).floor() as usize).max(2);
        let poster_w = (w - POSTER_GAP * (cols as f32 - 1.0)) / cols as f32;
        let row_h = poster_w * 1.5 + POSTER_TEXT + POSTER_GAP;
        let cw_tile_w = (w - POSTER_GAP * 3.0) / 4.0;
        let cw_h = if continuing.is_empty() || searching { 0.0 } else { 34.0 + cw_tile_w * 9.0 / 16.0 + 36.0 + GAP };
        let hero_h = if searching || hero.is_none() { 0.0 } else { HERO_HEIGHT + GAP + 10.0 };
        let grid_top = hero_h + cw_h + 44.0 + CHIPS_HEIGHT + 18.0;
        let rows = items.len().div_ceil(cols);
        let total = grid_top + rows as f32 * row_h + 10.0;

        let entries = chip_entries(&cat.movie_categories, self.library.fav_movies.len());
        let mut todo = None;
        let mut spot = None;
        let mut scroll = egui::ScrollArea::vertical().id_salt("movies_page").auto_shrink([false, false]);
        if std::mem::take(&mut self.movies.scroll_top) {
            scroll = scroll.vertical_scroll_offset(0.0);
        }
        let mut page = child(ui, full, Layout::top_down(Align::Min));
        scroll.show_viewport(&mut page, |ui, view| {
            ui.allocate_exact_size(Vec2::new(w, total), Sense::hover());
            let origin = ui.min_rect().min;
            let mut y = 0.0;
            if hero_h > 0.0 {
                let r = Rect::from_min_size(origin + Vec2::new(0.0, 0.0), Vec2::new(w, HERO_HEIGHT));
                if view.top() < HERO_HEIGHT {
                    let id = egui::Id::new("movie_banner");
                    let mut page = self.movies.banner;
                    banner::drag(ui, r, id, pages.len(), &mut page);
                    let (mut hero_ui, hero_rect) = banner::content_ui(ui, r, id);
                    if let Some(t) = self.movie_hero(&mut hero_ui, hero_rect, hero.as_ref().unwrap()) {
                        todo = Some(t);
                    }
                    banner::controls(ui, r, id, pages.len(), &mut page);
                    self.movies.banner = page;
                }
                y += hero_h;
            }
            if cw_h > 0.0 {
                section_title(ui, origin + Vec2::new(0.0, y), "Continue watching", None);
                let ty = y + 34.0;
                for (k, (id, prog)) in continuing.iter().enumerate() {
                    let r = Rect::from_min_size(origin + Vec2::new(k as f32 * (cw_tile_w + POSTER_GAP), ty), Vec2::new(cw_tile_w, cw_tile_w * 9.0 / 16.0));
                    if playing.as_deref() == Some(id.as_str()) {
                        spot = self.playing_tile(ui, r, &prog.title);
                    } else if let Some(t) = self.continue_tile(ui, r, id, prog) {
                        todo = Some(t);
                    }
                }
                y += cw_h;
            }

            // "All movies", count, sort, chips.
            let title = if searching { "Results" } else { "All movies" };
            section_title(ui, origin + Vec2::new(0.0, y + 4.0), title, Some(items.len()));
            let sort_rect = Rect::from_min_size(origin + Vec2::new(w - 220.0, y), Vec2::new(220.0, 38.0));
            let mut sort_ui = child(ui, sort_rect, Layout::right_to_left(Align::Center));
            let label = format!("Sort: {}", self.movies.sort.label());
            if theme::button(&mut sort_ui, Kind::Outline, Some(Icon::Sort), &label, None, 38.0, true).clicked() {
                todo = Some(Do::Sort);
            }
            y += 44.0;
            if !searching {
                let chips = Rect::from_min_size(origin + Vec2::new(0.0, y), Vec2::new(w, CHIPS_HEIGHT + 4.0));
                if let Some(f) = chips_row(ui, chips, &entries, &self.movies.filter, "movie_chips") {
                    todo = Some(Do::Filter(f));
                }
            }

            // Only the rows in view.
            let first = ((view.top() - grid_top).max(0.0) / row_h).floor() as usize;
            let last = (((view.bottom() - grid_top) / row_h).ceil().max(0.0) as usize + 1).min(rows);
            for row in first..last {
                for col in 0..cols {
                    let Some(&i) = items.get(row * cols + col) else { break };
                    let m = self.catalog.as_ref().unwrap().movies[i].clone();
                    let pos = origin + Vec2::new(col as f32 * (poster_w + POSTER_GAP), grid_top + row as f32 * row_h);
                    if let Some(t) = self.movie_poster(ui, pos, poster_w, &m) {
                        todo = Some(t);
                    }
                }
            }
            if items.is_empty() {
                let r = Rect::from_min_size(origin + Vec2::new(0.0, grid_top), Vec2::new(w, 120.0));
                let msg = if self.movies.filter == Filter::Favourites && !searching { "No favourite movies yet. Press ☆ on a movie to add it." } else { "No movies here." };
                super::message(ui, r, msg);
            }
        });

        match todo {
            Some(Do::Select(id)) => {
                // Picked from the search results: close the search so the banner shows it.
                if searching {
                    self.close_search();
                }
                // The banner turns to the picked movie (it goes first).
                self.movies.selected = Some(id);
                self.movies.banner = 0;
                self.movies.scroll_top = true;
            }
            Some(Do::Play(id, from_start)) => self.play_movie(&id, from_start),
            Some(Do::ToggleFav(id)) => {
                self.library.toggle_fav_movie(&id);
                self.library_changed();
            }
            Some(Do::Trailer(code)) => open_trailer(ui.ctx(), &code),
            Some(Do::Forget(id)) => {
                self.library.progress.remove(&movie_key(&id));
                self.library_changed();
            }
            Some(Do::Filter(f)) => self.movies.filter = f,
            Some(Do::Sort) => self.movies.sort = self.movies.sort.next(),
            Some(Do::Download(id)) => self.download_movie(&id),
            None => {}
        }
        spot
    }

    /// The Continue watching tile of the movie playing: the video itself,
    /// with play/pause.
    fn playing_tile(&mut self, ui: &mut egui::Ui, rect: Rect, title: &str) -> Option<VideoSpot> {
        let spot = self.mini_player(ui, rect, 10);
        let tl = self.timeline().map(|(t, _)| t);
        let p = ui.painter();
        let state = match tl {
            Some(t) if t.paused => format!("Paused · {} left", format_minutes(t.end - t.pos)),
            Some(t) => format!("Playing · {} left", format_minutes(t.end - t.pos)),
            None => "Loading…".to_string(),
        };
        let sg = p.layout_no_wrap(state, text::regular(12.0), theme::ACCENT);
        let t = theme::fit_text(p, title, text::semibold(13.0), theme::TEXT, rect.width() - sg.size().x - 12.0, 1);
        p.galley(pos2(rect.left(), rect.bottom() + 10.0), t, theme::TEXT);
        p.galley(pos2(rect.right() - sg.size().x, rect.bottom() + 11.0), sg, theme::ACCENT);
        spot
    }

    fn movie_hero(&mut self, ui: &mut egui::Ui, rect: Rect, m: &Movie) -> Option<Do> {
        let info = self.vod_info.get(&m.id).cloned();
        let p = ui.painter().clone();
        p.rect(rect, 16, Color32::from_rgb(0x18, 0x14, 0x1C), Stroke::new(1.0_f32, theme::LINE), StrokeKind::Inside);
        let split = rect.left() + rect.width() * 0.54;
        let art = Rect::from_min_max(pos2(split, rect.top()), rect.max);
        let backdrop = info.as_ref().map(|i| i.backdrop.clone()).filter(|b| !b.is_empty());
        let tex = match &backdrop {
            Some(url) => self.images.get(url, Size::Backdrop),
            None => self.images.get(&m.poster, Size::Poster),
        };
        let radius = egui::CornerRadius { nw: 0, sw: 0, ne: 16, se: 16 };
        match tex {
            Some(tex) => {
                theme::image_cover(&p, art.shrink(1.0), &tex, radius);
                // Blend the picture's left edge into the card.
                let fade = Rect::from_min_size(art.min, Vec2::new(90.0, art.height()));
                fade_left(&p, fade, Color32::from_rgb(0x18, 0x14, 0x1C));
            }
            None => {
                p.rect_filled(art.shrink(1.0), radius, theme::placeholder(&m.title));
            }
        }

        let left = Rect::from_min_max(rect.min + Vec2::new(40.0, 40.0), pos2(split - 30.0, rect.bottom() - 36.0));
        let mut y = left.top();
        if now_secs() - m.added < NEW_SECS {
            let b = theme::badge(&p, pos2(left.left(), y), "New this week", theme::ACCENT_SOFT, theme::ACCENT, false);
            y = b.bottom() + 12.0;
        }
        let title = theme::fit_text(&p, &m.title, text::bold(40.0), theme::TEXT, left.width(), 2);
        let th = title.size().y;
        p.galley(pos2(left.left(), y), title, theme::TEXT);
        y += th + 10.0;

        let cat = self.catalog.as_ref()?;
        let mut meta: Vec<String> = Vec::new();
        if !m.year.is_empty() {
            meta.push(m.year.clone());
        }
        match info.as_ref().map(|i| i.genre.clone()).filter(|g| !g.is_empty()) {
            Some(g) => meta.push(g.replace(", ", " · ")),
            None => meta.push(cat.movie_category(&m.category_id).to_string()),
        }
        if let Some(d) = info.as_ref().map(|i| i.duration_secs).filter(|&d| d > 0) {
            meta.push(format_minutes(d as f64).replace(" min", "m"));
        }
        if m.rating > 0.0 {
            meta.push(format!("★ {:.1}", m.rating));
        }
        let meta = meta.into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("   ");
        let mg = theme::fit_text(&p, &meta, text::regular(13.0), theme::MUTED, left.width() - 50.0, 1);
        let mw = mg.size().x;
        p.galley(pos2(left.left(), y), mg, theme::MUTED);
        if m.is_4k {
            let r = Rect::from_min_size(pos2(left.left() + mw + 12.0, y - 1.0), Vec2::new(30.0, 18.0));
            p.rect_stroke(r, 4, Stroke::new(1.0_f32, theme::MUTED), StrokeKind::Inside);
            p.text(r.center(), Align2::CENTER_CENTER, "4K", text::bold(10.0), theme::TEXT);
        }
        y += 30.0;
        let plot = info.as_ref().map(|i| i.plot.clone()).unwrap_or_default();
        let plot = if plot.is_empty() && info.is_none() { "Loading details…".to_string() } else { plot };
        let pg = theme::fit_text(&p, &plot, text::regular(14.0), theme::TEXT, left.width(), 3);
        let plot_h = pg.size().y;
        p.galley(pos2(left.left(), y), pg, Color32::from_gray(205));
        y += plot_h + 10.0;
        let cast = info.as_ref().map(|i| i.cast.clone()).unwrap_or_default();
        if !cast.is_empty() && y + 18.0 < left.bottom() - 60.0 {
            let cg = theme::fit_text(&p, &format!("With {cast}"), text::regular(12.0), theme::MUTED, left.width(), 1);
            p.galley(pos2(left.left(), y), cg, theme::MUTED);
        }

        let mut todo = None;
        let buttons = Rect::from_min_size(pos2(left.left(), left.bottom() - 48.0), Vec2::new(left.width(), 48.0));
        let mut row = child(ui, buttons, Layout::left_to_right(Align::Center));
        row.spacing_mut().item_spacing.x = 10.0;
        let progress = self.library.get(&movie_key(&m.id)).filter(|p| p.resumable()).cloned();
        let label = match &progress {
            Some(pr) => format!("Resume · {} left", format_minutes(pr.dur - pr.pos)),
            None => "Play".to_string(),
        };
        if theme::accent_button(&mut row, Some(Icon::Play), &label, 48.0, 110.0, true).clicked() {
            todo = Some(Do::Play(m.id.clone(), false));
        }
        if progress.is_some() && theme::button(&mut row, Kind::Soft, None, "From the start", None, 48.0, true).clicked() {
            todo = Some(Do::Play(m.id.clone(), true));
        }
        let trailer = info.as_ref().map(|i| i.trailer.clone()).filter(|t| !t.is_empty()).unwrap_or_else(|| m.trailer.clone());
        if !trailer.is_empty() && theme::button(&mut row, Kind::Soft, None, "Trailer", None, 48.0, true).clicked() {
            todo = Some(Do::Trailer(trailer));
        }
        let (star_rect, _) = row.allocate_exact_size(Vec2::splat(48.0), Sense::hover());
        row.painter().rect_filled(star_rect, 10, theme::RAISED);
        let fav = self.library.is_fav_movie(&m.id);
        if theme::star(&mut row, star_rect, fav, egui::Id::new(("hero_star", &m.id))).clicked() {
            todo = Some(Do::ToggleFav(m.id.clone()));
        }
        let (dl_rect, _) = row.allocate_exact_size(Vec2::splat(48.0), Sense::hover());
        if self.download_button(&mut row, dl_rect, &movie_key(&m.id), true) {
            todo = Some(Do::Download(m.id.clone()));
        }
        todo
    }

    fn continue_tile(&mut self, ui: &mut egui::Ui, rect: Rect, id: &str, prog: &crate::library::Progress) -> Option<Do> {
        let resp = ui.interact(rect, ui.id().with(("cw", id)), Sense::click());
        // ✕ in the corner takes it out of Continue watching.
        let remove = super::remove_button(ui, rect, ui.id().with(("cw_remove", id)));
        let p = ui.painter();
        match self.images.get(&prog.image, if prog.image.contains("w1280") { Size::Backdrop } else { Size::Poster }) {
            Some(tex) => theme::image_cover(p, rect, &tex, 10),
            None => {
                p.rect_filled(rect, 10, theme::placeholder(&prog.title));
            }
        }
        if resp.hovered() {
            p.rect_stroke(rect, 10, Stroke::new(2.0_f32, theme::ACCENT), StrokeKind::Inside);
        }
        p.circle_filled(rect.center(), 22.0, Color32::from_black_alpha(220));
        crate::icons::paint(p, Rect::from_center_size(rect.center() + Vec2::new(1.5, 0.0), Vec2::splat(14.0)), Icon::Play, Color32::WHITE);
        let bar = Rect::from_min_size(pos2(rect.left(), rect.bottom() - 4.0), Vec2::new(rect.width(), 4.0));
        theme::progress_bar(p, bar, prog.fraction());
        let left = format!("{} left", format_minutes(prog.dur - prog.pos));
        let lg = p.layout_no_wrap(left, text::regular(12.0), theme::MUTED);
        let title = theme::fit_text(p, &prog.title, text::semibold(13.0), theme::TEXT, rect.width() - lg.size().x - 12.0, 1);
        p.galley(pos2(rect.left(), rect.bottom() + 10.0), title, theme::TEXT);
        p.galley(pos2(rect.right() - lg.size().x, rect.bottom() + 11.0), lg, theme::MUTED);
        let mut todo = None;
        resp.context_menu(|ui| {
            if ui.button("Resume").clicked() {
                todo = Some(Do::Play(id.to_string(), false));
                ui.close_menu();
            }
            if ui.button("Play from the start").clicked() {
                todo = Some(Do::Play(id.to_string(), true));
                ui.close_menu();
            }
            if ui.button("Details").clicked() {
                todo = Some(Do::Select(id.to_string()));
                ui.close_menu();
            }
            if ui.button("Remove from Continue watching").clicked() {
                todo = Some(Do::Forget(id.to_string()));
                ui.close_menu();
            }
        });
        super::paint_remove_button(ui, rect, &remove);
        if remove.clicked() {
            return Some(Do::Forget(id.to_string()));
        }
        if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            return Some(Do::Play(id.to_string(), false));
        }
        todo
    }

    fn movie_poster(&mut self, ui: &mut egui::Ui, pos: egui::Pos2, w: f32, m: &Movie) -> Option<Do> {
        let rect = Rect::from_min_size(pos, Vec2::new(w, w * 1.5));
        let resp = ui.interact(rect, ui.id().with(("poster", &m.id)), Sense::click());
        let tex = self.images.get(&m.poster, Size::Poster);
        let selected = self.movies.selected.as_deref() == Some(m.id.as_str());
        let p = ui.painter();
        poster(p, rect, tex.as_ref(), &m.title);
        if m.rating > 0.0 {
            theme::badge(p, pos2(rect.right() - 8.0, rect.top() + 8.0), &format!("★ {:.1}", m.rating), Color32::from_black_alpha(230), Color32::WHITE, true);
        }
        if let Some(pr) = self.library.get(&movie_key(&m.id)).filter(|p| p.pos > 0.0) {
            let bar = Rect::from_min_size(pos2(rect.left() + 8.0, rect.bottom() - 10.0), Vec2::new(rect.width() - 16.0, 3.0));
            theme::progress_bar(p, bar, pr.fraction());
        }
        if self.library.is_fav_movie(&m.id) {
            let r = Rect::from_center_size(pos2(rect.left() + 18.0, rect.top() + 18.0), Vec2::splat(16.0));
            crate::icons::paint(p, r, Icon::StarFilled, theme::ACCENT);
        }
        if selected || resp.hovered() {
            let line = if selected { theme::ACCENT } else { theme::LINE_STRONGER };
            p.rect_stroke(rect, 10, Stroke::new(2.0_f32, line), StrokeKind::Inside);
        }
        let t = theme::fit_text(p, &m.title, text::semibold(13.0), theme::TEXT, w, 1);
        p.galley(pos2(rect.left(), rect.bottom() + 8.0), t, theme::TEXT);
        let cat = self.catalog.as_ref().map_or("", |c| c.movie_category(&m.category_id));
        let sub = [m.year.as_str(), cat].iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>().join(" · ");
        let s = theme::fit_text(p, &sub, text::regular(12.0), theme::MUTED, w, 1);
        p.galley(pos2(rect.left(), rect.bottom() + 28.0), s, theme::MUTED);

        let fav = self.library.is_fav_movie(&m.id);
        let mut todo = None;
        resp.context_menu(|ui| {
            if ui.button("Play").clicked() {
                todo = Some(Do::Play(m.id.clone(), false));
                ui.close_menu();
            }
            let label = if fav { "Remove from favourites" } else { "Add to favourites" };
            if ui.button(label).clicked() {
                todo = Some(Do::ToggleFav(m.id.clone()));
                ui.close_menu();
            }
        });
        let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        if resp.double_clicked() {
            return Some(Do::Play(m.id.clone(), false));
        }
        if resp.clicked() {
            return Some(Do::Select(m.id.clone()));
        }
        todo
    }
}

/// A poster, or a tinted placeholder with the title while it loads.
pub fn poster(p: &egui::Painter, rect: Rect, tex: Option<&egui::TextureHandle>, title: &str) {
    match tex {
        Some(tex) => theme::image_cover(p, rect, tex, 10),
        None => {
            p.rect_filled(rect, 10, theme::placeholder(title));
            let t = theme::fit_text(p, title, text::bold(17.0), theme::TEXT, rect.width() - 28.0, 3);
            p.galley(pos2(rect.left() + 14.0, rect.bottom() - 14.0 - t.size().y), t, theme::TEXT);
        }
    }
}

/// "All", "Favourites" and the categories that have something in them.
pub fn chip_entries(cats: &[crate::xtream::Category], favourites: usize) -> Vec<(Filter, String)> {
    let mut out = vec![(Filter::All, "All".to_string())];
    if favourites > 0 {
        out.push((Filter::Favourites, format!("★ Favourites ({favourites})")));
    }
    out.extend(cats.iter().filter(|c| c.count > 0).map(|c| (Filter::Category(c.id.clone()), c.name.clone())));
    out
}

/// A row of filter chips that scrolls sideways (with the wheel, too).
pub fn chips_row(ui: &mut egui::Ui, rect: Rect, entries: &[(Filter, String)], current: &Filter, id: &str) -> Option<Filter> {
    let mut picked = None;
    // Laid out from the top (not centred), so the chips sit inside the row
    // instead of being pushed down and cut off at the bottom.
    let mut row = child(ui, rect, Layout::left_to_right(Align::Min));
    row.set_clip_rect(rect.intersect(ui.clip_rect()));
    let hovered = ui.rect_contains_pointer(rect);
    let mut area = egui::ScrollArea::horizontal()
        .id_salt(id)
        .auto_shrink([false, true])
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden);
    if hovered {
        // Turn the mouse wheel into sideways scrolling over the chips, and
        // take it away from the page around them (Movies scrolls as a whole).
        let wheel = ui.ctx().input_mut(|i| {
            let wheel = i.raw_scroll_delta.y + i.raw_scroll_delta.x;
            i.raw_scroll_delta = Vec2::ZERO;
            i.smooth_scroll_delta = Vec2::ZERO;
            wheel
        });
        if wheel != 0.0 {
            let key = egui::Id::new((id, "offset"));
            let off: f32 = ui.ctx().data(|d| d.get_temp(key)).unwrap_or(0.0);
            let off = (off - wheel).max(0.0);
            ui.ctx().data_mut(|d| d.insert_temp(key, off));
            area = area.horizontal_scroll_offset(off);
        }
    }
    let out = area.show(&mut row, |ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        ui.horizontal_top(|ui| {
            for (filter, label) in entries {
                if theme::chip(ui, label, filter == current).clicked() {
                    picked = Some(filter.clone());
                }
            }
        });
    });
    let key = egui::Id::new((id, "offset"));
    ui.ctx().data_mut(|d| d.insert_temp(key, out.state.offset.x));
    picked
}

/// A horizontal fade from `color` (left) to transparent.
pub(crate) fn fade_left(p: &egui::Painter, rect: Rect, color: Color32) {
    let mut mesh = egui::Mesh::default();
    let clear = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 0);
    mesh.colored_vertex(rect.left_top(), color);
    mesh.colored_vertex(rect.right_top(), clear);
    mesh.colored_vertex(rect.left_bottom(), color);
    mesh.colored_vertex(rect.right_bottom(), clear);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 3, 2);
    p.add(mesh);
}

/// Opens a YouTube trailer (a video id or a full link) in the browser.
pub fn open_trailer(ctx: &egui::Context, code: &str) {
    let url = if code.starts_with("http") { code.to_string() } else { format!("https://www.youtube.com/watch?v={code}") };
    ctx.open_url(egui::OpenUrl::new_tab(url));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Draws a chip row off-screen and returns each chip's rect with the clip
    /// rect it is drawn with.
    fn chip_shapes() -> (Rect, Vec<(Rect, Rect)>) {
        let ctx = egui::Context::default();
        let row = Rect::from_min_size(pos2(20.0, 100.0), Vec2::new(600.0, CHIPS_HEIGHT + 4.0));
        let entries: Vec<(Filter, String)> =
            vec![(Filter::All, "All".into()), (Filter::Category("1".into()), "يعرض الآن عربي".into()), (Filter::Category("2".into()), "Action ☪".into())];
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), Vec2::new(800.0, 600.0))),
            ..Default::default()
        };
        crate::text::install_fonts(&ctx);
        let _ = ctx.run(input.clone(), |_| {});
        let out = ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                chips_row(ui, row, &entries, &Filter::All, "test_chips");
            });
        });
        let chips = out
            .shapes
            .iter()
            .filter_map(|c| match &c.shape {
                egui::Shape::Rect(r) if r.corner_radius.nw == 18 => Some((r.rect, c.clip_rect)),
                _ => None,
            })
            .collect();
        (row, chips)
    }

    #[test]
    fn chips_are_not_clipped() {
        let (row, chips) = chip_shapes();
        assert_eq!(chips.len(), 3, "all chips drawn");
        for (rect, clip) in chips {
            assert!(clip.contains_rect(rect), "chip {rect:?} cut by clip {clip:?} (row {row:?})");
        }
    }
}
