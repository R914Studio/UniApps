//! The Downloads tab: movies and episodes saved on the PC, with what's still
//! downloading (the iPad app's Downloads, for Windows). Click a finished one
//! to play it; right-click for more.

use super::{child, format_minutes, message, section_title};
use crate::downloads::{self, format_bytes, Item, Kind as DlKind, State};
use crate::icons::{self, Icon};
use crate::images::Size;
use crate::theme::{self, Kind};
use crate::{text, App, ConfirmDelete, Tab};
use eframe::egui::{self, pos2, Align, Color32, Layout, Rect, Sense, Shape, Stroke, StrokeKind, Vec2};

const ROW_HEIGHT: f32 = 88.0;
const THUMB: Vec2 = Vec2::new(112.0, 64.0);

enum Do {
    Play(Item, bool),
    Pause(String),
    Resume(String),
    Delete(String),
}

impl App {
    pub(crate) fn downloads_page(&mut self, ui: &mut egui::Ui) {
        let all = self.downloads.items();
        let needle = self.search[Tab::Downloads as usize].trim().to_lowercase();
        let items: Vec<Item> = all
            .iter()
            .filter(|i| needle.is_empty() || i.title.to_lowercase().contains(&needle) || i.series_title.to_lowercase().contains(&needle))
            .cloned()
            .collect();

        // Title, space used, Open folder, Delete all
        let top = Rect::from_min_size(ui.cursor().min, Vec2::new(ui.available_width(), 44.0));
        let title = section_title(ui, top.left_center() - Vec2::new(0.0, 12.0), "Downloads", Some(all.len()));
        let used = format!("Using {} · {} free on this PC", format_bytes(self.downloads.used_bytes()), format_bytes(downloads::free_bytes()));
        ui.painter().text(pos2(title.right() + 16.0, top.center().y), egui::Align2::LEFT_CENTER, used, text::regular(13.0), theme::MUTED);
        let mut bar = child(ui, top, Layout::right_to_left(Align::Center));
        bar.spacing_mut().item_spacing.x = 10.0;
        if !all.is_empty() && theme::button(&mut bar, Kind::Outline, Some(Icon::Trash), "Delete all", None, 40.0, true).clicked() {
            self.confirm_delete = Some(ConfirmDelete::All);
        }
        if theme::button(&mut bar, Kind::Outline, Some(Icon::List), "Open folder", None, 40.0, true)
            .on_hover_text(downloads::folder().display().to_string())
            .clicked()
        {
            let _ = std::fs::create_dir_all(downloads::folder());
            let _ = std::process::Command::new("explorer").arg(downloads::folder()).spawn();
        }
        ui.add_space(top.height() + 14.0);

        if items.is_empty() {
            let msg = if all.is_empty() {
                "Nothing downloaded yet. Use the download button on a movie or an episode to watch it offline."
            } else {
                "No downloads match the search."
            };
            let rect = ui.available_rect_before_wrap();
            let icon = Rect::from_center_size(rect.center() - Vec2::new(0.0, 40.0), Vec2::splat(40.0));
            icons::paint(ui.painter(), icon, Icon::Download, theme::MUTED);
            message(ui, rect, msg);
            return;
        }

        // Movies first (newest first), then each series' episodes in order.
        let mut movies: Vec<&Item> = items.iter().filter(|i| i.kind == DlKind::Movie).collect();
        movies.sort_by(|a, b| b.added.cmp(&a.added));
        let mut series: Vec<(String, Vec<&Item>)> = Vec::new();
        for it in items.iter().filter(|i| i.kind == DlKind::Episode) {
            match series.iter_mut().find(|(id, _)| *id == it.series_id) {
                Some((_, eps)) => eps.push(it),
                None => series.push((it.series_id.clone(), vec![it])),
            }
        }
        series.sort_by(|a, b| a.1[0].series_title.to_lowercase().cmp(&b.1[0].series_title.to_lowercase()));
        for (_, eps) in &mut series {
            eps.sort_by_key(|e| (e.season, e.episode));
        }

        let mut todo = None;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            if !movies.is_empty() {
                group_title(ui, "Movies");
                for it in &movies {
                    todo = self.download_row(ui, it).or(todo.take());
                }
            }
            for (_, eps) in &series {
                group_title(ui, &eps[0].series_title);
                for it in eps {
                    todo = self.download_row(ui, it).or(todo.take());
                }
            }
        });
        match todo {
            Some(Do::Play(item, from_start)) => self.play_download(&item, from_start),
            Some(Do::Pause(id)) => self.downloads.pause(&id),
            Some(Do::Resume(id)) => self.downloads.resume(&id),
            Some(Do::Delete(id)) => self.confirm_delete = Some(ConfirmDelete::One(id)),
            None => {}
        }
    }

    fn download_row(&mut self, ui: &mut egui::Ui, it: &Item) -> Option<Do> {
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), ROW_HEIGHT), Sense::click());
        let card = rect.shrink2(Vec2::new(0.0, 4.0));
        let p = ui.painter().clone();
        let fill = if resp.hovered() && it.state == State::Done { theme::RAISED } else { theme::CARD };
        p.rect(card, 10, fill, Stroke::new(1.0_f32, theme::LINE), StrokeKind::Inside);

        // Picture, with the episode number on episodes
        let thumb = Rect::from_min_size(pos2(card.left() + 12.0, card.center().y - THUMB.y / 2.0), THUMB);
        let seed = if it.series_title.is_empty() { &it.title } else { &it.series_title };
        match self.images.get(&it.image, Size::Poster) {
            Some(tex) => theme::image_cover(&p, thumb, &tex, 8),
            None => {
                p.rect_filled(thumb, 8, theme::placeholder(seed));
            }
        }
        if it.kind == DlKind::Episode {
            p.rect_filled(thumb, 8, Color32::from_black_alpha(if it.image.is_empty() { 0 } else { 110 }));
            p.text(thumb.center(), egui::Align2::CENTER_CENTER, format!("E{}", it.episode), text::bold(15.0), Color32::WHITE);
        }

        // Buttons on the right
        let buttons_w = 230.0;
        let right = Rect::from_min_max(pos2(card.right() - buttons_w - 12.0, card.top()), pos2(card.right() - 12.0, card.bottom()));
        let mut todo = None;
        let mut bar = child(ui, right, Layout::right_to_left(Align::Center));
        bar.spacing_mut().item_spacing.x = 8.0;
        match it.state {
            State::Done => {
                if theme::button(&mut bar, Kind::Soft, Some(Icon::Trash), "", None, 40.0, true).on_hover_text("Delete download").clicked() {
                    todo = Some(Do::Delete(it.id.clone()));
                }
                if theme::accent_button(&mut bar, Some(Icon::Play), "Play", 40.0, 96.0, true).clicked() {
                    todo = Some(Do::Play(it.clone(), false));
                }
            }
            State::Downloading | State::Queued => {
                if theme::button(&mut bar, Kind::Soft, Some(Icon::Close), "", None, 40.0, true).on_hover_text("Cancel download").clicked() {
                    todo = Some(Do::Delete(it.id.clone()));
                }
                if theme::button(&mut bar, Kind::Soft, Some(Icon::Pause), "Pause", None, 40.0, true).clicked() {
                    todo = Some(Do::Pause(it.id.clone()));
                }
            }
            State::Paused => {
                if theme::button(&mut bar, Kind::Soft, Some(Icon::Close), "", None, 40.0, true).on_hover_text("Cancel download").clicked() {
                    todo = Some(Do::Delete(it.id.clone()));
                }
                if theme::button(&mut bar, Kind::Soft, Some(Icon::Play), "Resume", None, 40.0, true).clicked() {
                    todo = Some(Do::Resume(it.id.clone()));
                }
            }
            State::Failed => {
                if theme::button(&mut bar, Kind::Soft, Some(Icon::Trash), "", None, 40.0, true).on_hover_text("Delete download").clicked() {
                    todo = Some(Do::Delete(it.id.clone()));
                }
                if theme::button(&mut bar, Kind::Soft, Some(Icon::Reload), "Retry", None, 40.0, true).clicked() {
                    todo = Some(Do::Resume(it.id.clone()));
                }
            }
        }

        // Title and state
        let x = thumb.right() + 16.0;
        let width = (right.left() - x - 16.0).max(60.0);
        let name = match it.kind {
            DlKind::Episode => format!("S{} · E{} · {}", it.season, it.episode, it.title),
            DlKind::Movie => it.title.clone(),
        };
        let title = theme::fit_text(&p, &name, text::semibold(15.0), theme::TEXT, width, 1);
        p.galley(pos2(x, card.top() + 16.0), title, theme::TEXT);
        let line2 = pos2(x, card.top() + 44.0);
        match it.state {
            State::Done => {
                let mut info = vec![format_bytes(it.total)];
                if it.duration_secs > 0 {
                    info.push(format_minutes(it.duration_secs as f64));
                }
                let g = p.layout_no_wrap(info.join(" · "), text::regular(13.0), theme::MUTED);
                let w = g.size().x;
                p.galley(line2, g, theme::MUTED);
                if let Some(prog) = self.library.get(&it.id).filter(|p| p.pos > 0.0) {
                    let bar = Rect::from_min_size(pos2(x + w + 12.0, line2.y + 7.0), Vec2::new(160.0_f32.min(width - w - 12.0).max(0.0), 3.0));
                    theme::progress_bar(&p, bar, if prog.finished() { 1.0 } else { prog.fraction() });
                }
            }
            State::Downloading | State::Queued | State::Paused => {
                let bar = Rect::from_min_size(line2 - Vec2::new(0.0, 2.0), Vec2::new(width.min(360.0), 4.0));
                theme::progress_bar(&p, bar, it.fraction());
                let status = if it.state == State::Queued {
                    if it.error.is_empty() { "Waiting…".to_string() } else { it.error.clone() }
                } else {
                    let paused = if it.state == State::Paused { "Paused · " } else { "" };
                    let size = if it.total > 0 { format!(" · {} of {}", format_bytes(it.received), format_bytes(it.total)) } else { format!(" · {}", format_bytes(it.received)) };
                    format!("{paused}{}%{size}", (it.fraction() * 100.0).floor())
                };
                let color = if it.state == State::Downloading { theme::ACCENT } else { theme::MUTED };
                p.galley(line2 + Vec2::new(0.0, 10.0), theme::fit_text(&p, &status, text::regular(13.0), color, width, 1), color);
                if it.state == State::Paused && !it.error.is_empty() {
                    p.galley(line2 + Vec2::new(0.0, 27.0), theme::fit_text(&p, &it.error, text::regular(12.0), theme::MUTED, width, 1), theme::MUTED);
                }
            }
            State::Failed => {
                let msg = if it.error.is_empty() { "Download failed." } else { it.error.as_str() };
                p.galley(line2, theme::fit_text(&p, msg, text::regular(13.0), theme::LIVE, width, 2), theme::LIVE);
            }
        }

        // Click to play, right-click for more
        resp.context_menu(|ui| {
            if it.state == State::Done {
                if ui.button("Play").clicked() {
                    todo = Some(Do::Play(it.clone(), false));
                    ui.close_menu();
                }
                if ui.button("Play from the start").clicked() {
                    todo = Some(Do::Play(it.clone(), true));
                    ui.close_menu();
                }
            }
            if matches!(it.state, State::Downloading | State::Queued) && ui.button("Pause").clicked() {
                todo = Some(Do::Pause(it.id.clone()));
                ui.close_menu();
            }
            if it.state == State::Paused && ui.button("Resume").clicked() {
                todo = Some(Do::Resume(it.id.clone()));
                ui.close_menu();
            }
            let label = if it.state == State::Done { "Delete download" } else { "Cancel download" };
            if ui.button(label).clicked() {
                todo = Some(Do::Delete(it.id.clone()));
                ui.close_menu();
            }
        });
        if it.state == State::Done && resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() && todo.is_none() {
            todo = Some(Do::Play(it.clone(), false));
        }
        todo
    }

    /// Download a movie or episode, drawn in `rect`: an arrow, a progress ring
    /// while it downloads (click to pause, again to resume), a check when it's
    /// on the PC (click to delete). Returns true when a new download should start.
    pub(crate) fn download_button(&mut self, ui: &mut egui::Ui, rect: Rect, id: &str, boxed: bool) -> bool {
        let item = self.downloads.item(id);
        let resp = ui.interact(rect, ui.id().with(("download", id)), Sense::click());
        let p = ui.painter();
        if boxed {
            let fill = if resp.hovered() { theme::LINE_STRONG } else { theme::RAISED };
            p.rect_filled(rect, 10, fill);
        } else if resp.hovered() {
            p.rect_filled(rect, 8, theme::RAISED);
        }
        let c = rect.center();
        let state = item.as_ref().map(|i| i.state);
        match state {
            None => icons::paint(p, Rect::from_center_size(c, Vec2::splat(18.0)), Icon::Download, theme::TEXT),
            Some(State::Queued | State::Downloading | State::Paused) => {
                let paused = state == Some(State::Paused);
                let fraction = item.as_ref().map_or(0.0, |i| i.fraction()).max(0.02);
                p.circle_stroke(c, 10.0, Stroke::new(3.0_f32, theme::LINE_STRONGER));
                let steps = 40;
                let points: Vec<egui::Pos2> = (0..=steps)
                    .map(|k| {
                        let a = -std::f32::consts::FRAC_PI_2 + std::f32::consts::TAU * fraction * k as f32 / steps as f32;
                        pos2(c.x + 10.0 * a.cos(), c.y + 10.0 * a.sin())
                    })
                    .collect();
                let ring = if paused { theme::MUTED } else { theme::ACCENT };
                p.add(Shape::line(points, Stroke::new(3.0_f32, ring)));
                let (glyph, color) = if paused { (Icon::Play, theme::TEXT) } else { (Icon::Pause, theme::ACCENT) };
                icons::paint(p, Rect::from_center_size(c, Vec2::splat(8.0)), glyph, color);
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(300));
            }
            Some(State::Done) => icons::paint(p, Rect::from_center_size(c, Vec2::splat(18.0)), Icon::Check, theme::ACCENT),
            Some(State::Failed) => icons::paint(p, Rect::from_center_size(c, Vec2::splat(18.0)), Icon::Reload, theme::LIVE),
        }
        let tip = match (&item, state) {
            (_, None) => "Download to watch offline".to_string(),
            (_, Some(State::Queued)) => "Waiting to download… (click to pause)".to_string(),
            (Some(i), Some(State::Downloading)) => format!("Downloading {}% (click to pause)", (i.fraction() * 100.0).floor()),
            (Some(i), Some(State::Paused)) => format!("Paused at {}% (click to resume)", (i.fraction() * 100.0).floor()),
            (_, Some(State::Done)) => "Downloaded (click to delete)".to_string(),
            _ => "Download failed (click to retry)".to_string(),
        };
        let resp = resp.on_hover_text(tip).on_hover_cursor(egui::CursorIcon::PointingHand);
        let mut start = false;
        if resp.clicked() {
            match state {
                None => start = true,
                Some(State::Queued | State::Downloading) => self.downloads.pause(id),
                Some(State::Paused | State::Failed) => self.downloads.resume(id),
                Some(State::Done) => self.confirm_delete = Some(ConfirmDelete::One(id.to_string())),
            }
        }
        if state.is_some_and(|s| s != State::Done) {
            resp.context_menu(|ui| {
                if ui.button("Cancel download").clicked() {
                    self.downloads.delete(id);
                    ui.close_menu();
                }
            });
        }
        start
    }

    /// "Delete this download?" / "Delete all downloads?"
    pub(crate) fn confirm_delete_window(&mut self, ctx: &egui::Context) {
        let Some(what) = self.confirm_delete.clone() else { return };
        let (title, body, action) = match &what {
            ConfirmDelete::One(id) => {
                let item = self.downloads.item(id);
                let done = item.as_ref().is_some_and(|i| i.state == State::Done);
                let name = item.as_ref().map_or(String::new(), |i| match i.kind {
                    DlKind::Episode => format!("{} · S{} E{}", i.series_title, i.season, i.episode),
                    DlKind::Movie => i.title.clone(),
                });
                if done {
                    ("Delete this download?".to_string(), format!("{name} will be removed from this PC. You can download it again later."), "Delete download")
                } else {
                    ("Cancel this download?".to_string(), format!("{name} stops downloading, and what was downloaded is removed."), "Cancel download")
                }
            }
            ConfirmDelete::All => {
                let n = self.downloads.items().len();
                ("Delete all downloads?".to_string(), format!("All {n} downloads are removed. This frees {} on this PC.", format_bytes(self.downloads.used_bytes())), "Delete all")
            }
        };
        let mut close = false;
        egui::Modal::new(egui::Id::new("confirm_delete")).show(ctx, |ui| {
            ui.set_width(380.0);
            ui.label(egui::RichText::new(title).font(text::semibold(17.0)).color(theme::TEXT));
            ui.add_space(6.0);
            ui.label(egui::RichText::new(body).color(theme::MUTED));
            ui.add_space(14.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if theme::accent_button(ui, Some(Icon::Trash), action, 40.0, 0.0, true).clicked() {
                    match &what {
                        ConfirmDelete::One(id) => self.downloads.delete(id),
                        ConfirmDelete::All => self.downloads.delete_all(),
                    }
                    close = true;
                }
                if theme::button(ui, Kind::Outline, None, "Keep", None, 40.0, true).clicked() {
                    close = true;
                }
            });
            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                close = true;
            }
        });
        if close {
            self.confirm_delete = None;
        }
    }
}

fn group_title(ui: &mut egui::Ui, title: &str) {
    ui.add_space(6.0);
    ui.label(egui::RichText::new(text::display(title)).font(text::bold(16.0)).color(theme::TEXT));
    ui.add_space(2.0);
}
