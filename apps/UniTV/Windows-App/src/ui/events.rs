//! The Live Events tab: matches and other live programmes from the TV guide
//! in the next 72 hours (see events.rs), by day. Click an event to watch its
//! channel, or one of its channels to watch that one.

use super::{child, clock, day_label, section_title};
use crate::epg::now_secs;
use crate::events::{Kind, LiveEvent};
use crate::theme;
use crate::{text, App, Tab};
use eframe::egui::{self, pos2, Align, Align2, Color32, Layout, Rect, Sense, Stroke, StrokeKind, Vec2};

const DAY_ROW: f32 = 46.0;
const EVENT_ROW: f32 = 86.0;
const ROW_GAP: f32 = 8.0;
const CHIP_H: f32 = 34.0;

enum Row {
    Day(String),
    Event(usize),
}

impl App {
    /// Finds the live events once both the lists and the guide are in (when
    /// the app opens, or after a new account).
    pub(crate) fn refresh_events(&mut self) {
        if self.events.is_some() {
            return;
        }
        if let (Some(cat), Some(guide)) = (&self.catalog, &self.guide) {
            self.events = Some(crate::events::find(cat, guide, now_secs()));
        }
    }

    pub(crate) fn events_page(&mut self, ui: &mut egui::Ui) {
        self.refresh_events();
        let full = ui.available_rect_before_wrap();
        let w = full.width();
        let Some(all) = self.events.clone() else {
            super::message(ui, full, "Reading the TV guide for live events…");
            return;
        };

        // Search and the kind filter.
        let needle = self.search[Tab::Events as usize].trim().to_lowercase();
        let cat = self.catalog.as_ref();
        let channel_names = |e: &LiveEvent| -> String {
            e.channels.iter().filter_map(|id| cat.and_then(|c| c.live(id)).map(|s| s.name_lc.clone())).collect::<Vec<_>>().join(" ")
        };
        let found: Vec<&LiveEvent> = all
            .iter()
            .filter(|e| {
                needle.is_empty()
                    || e.title.to_lowercase().contains(&needle)
                    || e.desc.to_lowercase().contains(&needle)
                    || channel_names(e).contains(&needle)
            })
            .collect();
        let kinds: Vec<(Kind, usize)> =
            Kind::ALL.iter().map(|&k| (k, found.iter().filter(|e| e.kind == k).count())).filter(|(_, n)| *n > 0).collect();
        if self.events_filter.is_some_and(|k| !kinds.iter().any(|(kk, _)| *kk == k)) {
            self.events_filter = None;
        }
        let shown: Vec<&LiveEvent> = found.iter().copied().filter(|e| self.events_filter.is_none_or(|k| e.kind == k)).collect();

        // Title, then what this is, then the kind chips.
        let title = if needle.is_empty() { "Live events" } else { "Results" };
        section_title(ui, full.min + Vec2::new(0.0, 4.0), title, Some(shown.len()));
        ui.painter().text(
            pos2(full.right(), full.top() + 16.0),
            Align2::RIGHT_CENTER,
            "Sport and live programmes in the next 72 hours, from the TV guide · found when UniTV opened",
            text::regular(13.0),
            theme::MUTED,
        );
        let chips = Rect::from_min_size(full.min + Vec2::new(0.0, 46.0), Vec2::new(w, CHIP_H + 6.0));
        let mut chips_ui = child(ui, chips, Layout::left_to_right(Align::Min));
        chips_ui.spacing_mut().item_spacing.x = 8.0;
        if theme::chip(&mut chips_ui, &format!("All ({})", found.len()), self.events_filter.is_none()).clicked() {
            self.events_filter = None;
        }
        for (k, n) in &kinds {
            if theme::chip(&mut chips_ui, &format!("{} ({n})", k.label()), self.events_filter == Some(*k)).clicked() {
                self.events_filter = Some(*k);
            }
        }

        let list = Rect::from_min_max(pos2(full.left(), chips.bottom() + 14.0), full.max);
        if shown.is_empty() {
            let msg = if all.is_empty() {
                "No live events in the TV guide for the next 72 hours."
            } else {
                "No live events match."
            };
            super::message(ui, Rect::from_min_size(list.min, Vec2::new(w, 120.0)), msg);
            return;
        }

        // Rows: a heading for each day, then its events.
        let mut rows: Vec<(Row, f32)> = Vec::new();
        let mut day = String::new();
        for (i, e) in shown.iter().enumerate() {
            let d = day_label(e.start.max(now_secs()));
            if d != day {
                rows.push((Row::Day(d.clone()), DAY_ROW));
                day = d;
            }
            rows.push((Row::Event(i), EVENT_ROW + ROW_GAP));
        }
        let mut tops = Vec::with_capacity(rows.len());
        let mut y = 0.0;
        for (_, h) in &rows {
            tops.push(y);
            y += h;
        }
        let total = y + 10.0;

        let mut watch: Option<String> = None;
        let mut list_ui = child(ui, list, Layout::top_down(Align::Min));
        list_ui.set_clip_rect(list.intersect(ui.clip_rect()));
        egui::ScrollArea::vertical().id_salt("events_list").auto_shrink([false, false]).show_viewport(&mut list_ui, |ui, view| {
            ui.allocate_exact_size(Vec2::new(w, total), Sense::hover());
            let origin = ui.min_rect().min;
            for (k, (row, h)) in rows.iter().enumerate() {
                let top = tops[k];
                if top + h < view.top() || top > view.bottom() {
                    continue;
                }
                match row {
                    Row::Day(label) => {
                        let p = ui.painter();
                        p.text(origin + Vec2::new(2.0, top + 26.0), Align2::LEFT_CENTER, label, text::bold(17.0), theme::TEXT);
                    }
                    Row::Event(i) => {
                        let r = Rect::from_min_size(origin + Vec2::new(0.0, top), Vec2::new(w, EVENT_ROW));
                        if let Some(id) = self.event_row(ui, r, shown[*i]) {
                            watch = Some(id);
                        }
                    }
                }
            }
        });
        if let Some(id) = watch {
            self.watch_live(&id);
        }
    }

    /// One event: time, LIVE now, kind, title, details and its channels.
    /// Returns the channel to watch when clicked.
    fn event_row(&mut self, ui: &mut egui::Ui, rect: Rect, e: &LiveEvent) -> Option<String> {
        let now = now_secs();
        let on_now = e.start <= now && now < e.stop;
        let resp = ui.interact(rect, ui.id().with(("event", e.start, &e.title)), Sense::click());
        let p = ui.painter().clone();
        let fill = if resp.hovered() { theme::RAISED } else { theme::CARD };
        let line = if on_now { theme::SELECTED_LINE } else { theme::LINE };
        p.rect(rect, 12, fill, Stroke::new(1.0_f32, line), StrokeKind::Inside);

        // Time, and LIVE while it's on.
        let x = rect.left() + 18.0;
        p.text(pos2(x, rect.top() + 24.0), Align2::LEFT_CENTER, clock(e.start), text::bold(18.0), theme::TEXT);
        p.text(pos2(x, rect.top() + 46.0), Align2::LEFT_CENTER, format!("until {}", clock(e.stop)), text::regular(12.0), theme::MUTED);
        if on_now {
            theme::badge(&p, pos2(x, rect.top() + 60.0), "● LIVE", theme::LIVE, Color32::WHITE, false);
        }

        // Channels on the right: logos and names; "+N more".
        let mut todo = None;
        let cat = self.catalog.as_ref();
        let streams: Vec<crate::xtream::LiveStream> = e.channels.iter().filter_map(|id| cat.and_then(|c| c.live(id)).cloned()).collect();
        let chip_w = 190.0;
        let max_chips = (((rect.width() - 520.0) / (chip_w + 8.0)).floor() as usize).clamp(1, 3);
        let mut cx = rect.right() - 14.0;
        let extra = streams.len().saturating_sub(max_chips);
        if extra > 0 {
            let g = p.layout_no_wrap(format!("+{extra} more"), text::semibold(12.0), theme::MUTED);
            cx -= g.size().x;
            p.galley(pos2(cx, rect.center().y - g.size().y / 2.0), g, theme::MUTED);
            cx -= 10.0;
        }
        for s in streams.iter().take(max_chips).rev() {
            let chip = Rect::from_min_size(pos2(cx - chip_w, rect.center().y - 22.0), Vec2::new(chip_w, 44.0));
            cx = chip.left() - 8.0;
            let cresp = ui.interact(chip, ui.id().with(("event_channel", e.start, &e.title, &s.id)), Sense::click());
            let cfill = if cresp.hovered() { theme::ACCENT_SOFT } else { theme::SURFACE };
            p.rect(chip, 10, cfill, Stroke::new(1.0_f32, if cresp.hovered() { theme::SELECTED_LINE } else { theme::LINE_STRONG }), StrokeKind::Inside);
            let logo = Rect::from_min_size(chip.min + Vec2::new(6.0, 6.0), Vec2::splat(32.0));
            self.channel_logo(&p, logo, s);
            let name = theme::fit_text(&p, &s.title, text::semibold(13.0), theme::TEXT, chip.right() - logo.right() - 16.0, 1);
            p.galley(pos2(logo.right() + 8.0, chip.center().y - name.size().y / 2.0), name, theme::TEXT);
            if cresp.on_hover_text(format!("Watch {}", s.name)).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                todo = Some(s.id.clone());
            }
        }

        // Kind, title and details in between.
        let tx = rect.left() + 120.0;
        let tw = (cx - tx - 12.0).max(80.0);
        let kind = e.kind.label().to_uppercase();
        p.text(pos2(tx, rect.top() + 18.0), Align2::LEFT_CENTER, kind, text::semibold(11.0), theme::ACCENT);
        let t = theme::fit_text(&p, &e.title, text::bold(16.0), theme::TEXT, tw, 1);
        p.galley(pos2(tx, rect.top() + 28.0), t, theme::TEXT);
        if !e.desc.is_empty() {
            let d = theme::fit_text(&p, &e.desc, text::regular(12.5), theme::MUTED, tw, 1);
            p.galley(pos2(tx, rect.top() + 54.0), d, theme::MUTED);
        }

        let first = streams.first().map(|s| s.id.clone());
        let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        let resp = if e.desc.is_empty() { resp } else { resp.on_hover_text(&e.desc) };
        if todo.is_none() && resp.clicked() {
            todo = first;
        }
        todo
    }
}
