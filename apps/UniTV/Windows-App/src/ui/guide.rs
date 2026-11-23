//! The TV guide grid of the Live tab: the channels of the current category
//! down the side, time across, programmes as blocks.

use super::{child, clock, day_label};
use crate::epg::{now_secs, Programme};
use crate::icons::Icon;
use crate::theme::{self, Kind};
use crate::{text, App, Tab};
use eframe::egui::{self, pos2, Align, Align2, Color32, Layout, Rect, Sense, Stroke, StrokeKind, Vec2};

const CHANNEL_COL: f32 = 210.0;
const ROW: f32 = 62.0;
const RULER: f32 = 34.0;
/// Width of one minute.
const PX_PER_MIN: f32 = 4.4;
/// How far the grid reaches, from half an hour ago.
const HOURS_AHEAD: i64 = 26;

enum Do {
    Watch(String),
    Catchup(String, Programme),
}

impl App {
    pub(crate) fn guide_view(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let header = Rect::from_min_size(rect.min, Vec2::new(rect.width(), 40.0));
        let mut head = child(ui, header, Layout::left_to_right(Align::Center));
        head.spacing_mut().item_spacing.x = 14.0;
        head.label(egui::RichText::new("TV guide").font(text::bold(20.0)).color(theme::TEXT));
        let now = now_secs();
        let note = match &self.guide {
            Some(g) => format!("{} · {} · {} channels with programme info", day_label(now), clock(now), g.channels()),
            None if self.guide_rx.is_some() => "Downloading the guide…".into(),
            None => "No guide from your provider.".into(),
        };
        head.label(egui::RichText::new(note).size(13.0).color(theme::MUTED));
        head.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if theme::button(ui, Kind::Outline, Some(Icon::List), "Channel list", None, 38.0, true).clicked() {
                self.live.guide = false;
            }
        });

        let card = Rect::from_min_max(pos2(rect.left(), header.bottom() + 14.0), rect.max);
        ui.painter().rect(card, 14, theme::CARD, Stroke::new(1.0_f32, theme::LINE), StrokeKind::Inside);
        self.refresh_live_list();
        let items = self.live.list.items.clone();
        if items.is_empty() {
            super::message(ui, card, "No channels here.");
            return;
        }
        let t0 = now - now.rem_euclid(1800) - 1800;
        let t1 = t0 + HOURS_AHEAD * 3600;
        let x_of = |t: i64| CHANNEL_COL + (t - t0) as f32 / 60.0 * PX_PER_MIN;
        let content = Vec2::new(x_of(t1), RULER + items.len() as f32 * ROW);
        let inner = card.shrink(1.0);
        let mut grid_ui = child(ui, inner, Layout::top_down(Align::Min));
        grid_ui.set_clip_rect(inner);
        let mut todo = None;
        egui::ScrollArea::both().id_salt("guide_grid").auto_shrink([false, false]).show_viewport(&mut grid_ui, |ui, view| {
            let (_, _) = ui.allocate_exact_size(content, Sense::hover());
            let origin = ui.min_rect().min;
            let at = |x: f32, y: f32| pos2(origin.x + x, origin.y + y);
            let clip = Rect::from_min_size(at(view.left(), view.top()), view.size());
            let p = ui.painter().with_clip_rect(clip);
            let first = ((view.top() - RULER).max(0.0) / ROW).floor() as usize;
            let last = (((view.bottom() - RULER) / ROW).ceil() as usize + 1).min(items.len());
            let (vt0, vt1) = (
                t0 + ((view.left() - CHANNEL_COL).max(0.0) / PX_PER_MIN * 60.0) as i64 - 3600,
                t0 + ((view.right() - CHANNEL_COL) / PX_PER_MIN * 60.0) as i64 + 60,
            );
            let pointer = ui.ctx().pointer_hover_pos();

            for row in first..last {
                let s = self.catalog.as_ref().unwrap().live[items[row]].clone();
                let y = RULER + row as f32 * ROW;
                p.hline(clip.x_range(), origin.y + y + ROW - 0.5, Stroke::new(1.0_f32, theme::LINE));
                let progs: Vec<Programme> = self
                    .guide
                    .as_ref()
                    .map(|g| g.programmes(&s.epg_id).iter().filter(|p| p.stop > vt0 && p.start < vt1).cloned().collect())
                    .unwrap_or_default();
                if progs.is_empty() {
                    let r = Rect::from_min_max(at(view.left().max(CHANNEL_COL) + 8.0, y + 8.0), at(view.right() - 8.0, y + ROW - 8.0));
                    p.text(r.left_center() + Vec2::new(12.0, 0.0), Align2::LEFT_CENTER, "No programme info", text::regular(12.0), theme::DISABLED);
                }
                for prog in progs {
                    let x0 = x_of(prog.start.max(t0));
                    let x1 = x_of(prog.stop.min(t1));
                    let r = Rect::from_min_max(at(x0 + 2.0, y + 6.0), at(x1 - 2.0, y + ROW - 6.0));
                    if r.width() < 2.0 {
                        continue;
                    }
                    let on_now = prog.start <= now && now < prog.stop;
                    let past = prog.stop <= now;
                    let replayable = past && s.archive_days > 0 && prog.start >= now - s.archive_days as i64 * 86400;
                    let hovered = pointer.is_some_and(|ptr| r.contains(ptr) && clip.contains(ptr));
                    let fill = match (on_now, hovered) {
                        (true, _) => theme::ACCENT_SOFT,
                        (false, true) => theme::LINE_STRONG,
                        (false, false) => theme::RAISED,
                    };
                    let line = if on_now { theme::SELECTED_LINE } else { Color32::TRANSPARENT };
                    p.rect(r, 8, fill, Stroke::new(1.0_f32, line), StrokeKind::Inside);
                    // Keep the text in view when the block starts left of it.
                    let tx = r.left().max(origin.x + view.left() + CHANNEL_COL) + 10.0;
                    let tw = r.right() - tx - 8.0;
                    if tw > 16.0 {
                        let color = if past && !replayable { theme::MUTED } else { theme::TEXT };
                        let t = theme::fit_text(&p, &prog.title, text::semibold(13.0), color, tw, 1);
                        p.galley(pos2(tx, r.top() + 9.0), t, color);
                        let mut note = format!("{}–{}", clock(prog.start), clock(prog.stop));
                        if replayable {
                            note.push_str(" · Catch-up");
                        }
                        let n = theme::fit_text(&p, &note, text::regular(11.0), theme::MUTED, tw, 1);
                        p.galley(pos2(tx, r.bottom() - 9.0 - n.size().y), n, theme::MUTED);
                    }
                    let id = ui.id().with(("prog", &s.id, prog.start));
                    let resp = ui.interact(r.intersect(clip), id, Sense::click());
                    let resp = if prog.desc.is_empty() { resp } else { resp.on_hover_text(&prog.desc) };
                    if on_now || replayable {
                        let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                        if resp.clicked() {
                            todo = Some(if on_now { Do::Watch(s.id.clone()) } else { Do::Catchup(s.id.clone(), prog.clone()) });
                        }
                    }
                }
            }

            // "Now" line over the programmes, under the pinned column and ruler.
            let nx = origin.x + x_of(now);
            p.vline(nx, (origin.y + view.top() + RULER)..=(origin.y + view.bottom()), Stroke::new(2.0_f32, theme::ACCENT));

            // Pinned channel column.
            let col = Rect::from_min_size(at(view.left(), view.top() + RULER), Vec2::new(CHANNEL_COL, view.height() - RULER));
            p.rect_filled(col, 0, theme::CARD);
            p.vline(col.right(), col.y_range(), Stroke::new(1.0_f32, theme::LINE));
            for row in first..last {
                let s = self.catalog.as_ref().unwrap().live[items[row]].clone();
                let y = RULER + row as f32 * ROW;
                let r = Rect::from_min_size(at(view.left(), y), Vec2::new(CHANNEL_COL, ROW));
                let resp = ui.interact(r.intersect(col), ui.id().with(("guide_ch", &s.id)), Sense::click());
                if resp.hovered() {
                    p.rect_filled(r, 0, theme::RAISED);
                }
                let logo = Rect::from_center_size(pos2(r.left() + 34.0, r.center().y), Vec2::splat(40.0));
                self.channel_logo(&p, logo, &s);
                let name = theme::fit_text(&p, &s.title, text::bold(13.0), theme::TEXT, CHANNEL_COL - 76.0, 2);
                p.galley(pos2(r.left() + 64.0, r.center().y - name.size().y / 2.0), name, theme::TEXT);
                p.hline(r.x_range(), r.bottom() - 0.5, Stroke::new(1.0_f32, theme::LINE));
                if resp.on_hover_text("Watch").on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    todo = Some(Do::Watch(s.id.clone()));
                }
            }

            // Pinned time ruler.
            let ruler = Rect::from_min_size(at(view.left(), view.top()), Vec2::new(view.width(), RULER));
            p.rect_filled(ruler, 0, theme::SURFACE);
            p.hline(ruler.x_range(), ruler.bottom() - 0.5, Stroke::new(1.0_f32, theme::LINE_STRONG));
            let mut t = t0;
            while t <= t1 {
                let x = origin.x + x_of(t);
                if x > ruler.left() + CHANNEL_COL - 4.0 {
                    let c = clock(t);
                    let label = if c == "00:00" { day_label(t) } else { c };
                    p.text(pos2(x + 6.0, ruler.center().y), Align2::LEFT_CENTER, label, text::semibold(12.0), theme::MUTED);
                    p.vline(x, (ruler.bottom() - 8.0)..=ruler.bottom(), Stroke::new(1.0_f32, theme::LINE_STRONG));
                }
                t += 1800;
            }
            if nx > ruler.left() + CHANNEL_COL {
                theme::badge(&p, pos2(nx - 22.0, ruler.top() + 7.0), &clock(now), theme::ACCENT, theme::BG, false);
            }
            let corner = Rect::from_min_size(ruler.min, Vec2::new(CHANNEL_COL, RULER));
            p.rect_filled(corner, 0, theme::SURFACE);
            let what = if self.search[Tab::Live as usize].trim().is_empty() { "Channels" } else { "Results" };
            p.text(corner.left_center() + Vec2::new(16.0, 0.0), Align2::LEFT_CENTER, what, text::semibold(12.0), theme::MUTED);
        });
        match todo {
            Some(Do::Watch(id)) => {
                self.live.selected = Some(id.clone());
                self.watch_live(&id);
            }
            Some(Do::Catchup(id, prog)) => self.play_catchup(&id, &prog),
            None => {}
        }
    }
}
