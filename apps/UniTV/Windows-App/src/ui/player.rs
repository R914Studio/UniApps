//! The player card (video, seek row, controls), the full player page, and
//! the fullscreen and picture-in-picture views.

use super::{child, format_duration};
use crate::icons::{self, Icon};
use crate::player::Timeline;
use crate::theme::{self, Kind};
use crate::{text, App, Media, Tab, VideoSpot, CHANNEL_NAME_SHOWN, LIVE_SLACK_SECS, SKIP_SECS};
use eframe::egui::{self, pos2, Align, Color32, CornerRadius, FontId, Layout, Rect, RichText, Sense, Stroke, StrokeKind, Vec2};
use std::time::Duration;

/// Corner radius of the player card (the video's top corners follow it).
pub const CARD_RADIUS: u8 = 14;
const PIP_TOOLBAR_HEIGHT: f32 = 30.0;
const PIP_GRIP_SIZE: f32 = 18.0;

impl App {
    /// Where playback is: the timeshift buffer of a live channel (with its
    /// window), or position and length of a movie.
    pub(crate) fn timeline(&self) -> Option<(Timeline, f64)> {
        let p = self.player.as_ref().filter(|p| p.is_playing())?;
        let mut tl = p.timeline()?;
        if p.is_vod() {
            return Some((tl, tl.end));
        }
        if p.timeshift_secs() <= 0.0 {
            return None;
        }
        // Only offer the configured window even if mpv holds a bit more.
        tl.start = tl.start.max(tl.end - p.timeshift_secs());
        Some((tl, p.timeshift_secs()))
    }

    /// Seek to `t`, kept inside what can be played.
    pub(crate) fn seek_to(&mut self, tl: &Timeline, t: f64) {
        let Some(p) = &self.player else { return };
        let last = if p.is_vod() { tl.end - 2.0 } else { tl.end - 1.0 };
        p.seek_to(t.clamp(tl.start, last.max(tl.start)));
    }

    pub(crate) fn go_live(&mut self, tl: &Timeline) {
        self.seek_to(tl, tl.end);
        if let Some(p) = &self.player {
            p.set_paused(false);
        }
    }

    /// Height of the rows under the video.
    pub(crate) fn controls_height(&self) -> f32 {
        let seek_row = self.is_vod() || self.cfg.timeshift_minutes > 0;
        if seek_row {
            14.0 + 32.0 + 14.0 + 52.0 + 16.0
        } else {
            14.0 + 52.0 + 16.0
        }
    }

    /// The player card filling `card`: video on top, seek row and controls
    /// under it. `idle` is shown in the video area when nothing plays.
    pub(crate) fn player_card(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, card: Rect, idle: &str) -> VideoSpot {
        let timeline = self.timeline();
        if timeline.is_none() {
            self.seek_drag = None;
        }
        let vod = self.is_vod();
        let controls_h = self.controls_height();
        ui.painter().rect(card, CARD_RADIUS, theme::CARD, Stroke::new(1.0_f32, theme::LINE), StrokeKind::Inside);
        let video = Rect::from_min_max(card.min + Vec2::splat(1.0), pos2(card.right() - 1.0, card.bottom() - controls_h));
        let top = CARD_RADIUS - 1;
        ui.painter().rect_filled(video, CornerRadius { nw: top, ne: top, sw: 0, se: 0 }, Color32::BLACK);
        if self.reconnect_at.is_some() {
            video_message(ui, video, "Reconnecting…");
        } else if !self.is_playing() {
            video_message(ui, video, idle);
        }
        if ui.interact(video, ui.id().with("video"), Sense::click()).double_clicked() {
            self.unpreview();
            self.set_fullscreen(ctx, true);
        }
        let holes = if self.is_playing() { self.video_badges(ui, video, timeline) } else { Vec::new() };

        let controls = Rect::from_min_max(pos2(card.left() + 18.0, video.bottom() + 14.0), pos2(card.right() - 18.0, card.bottom() - 16.0));
        if controls_h > 100.0 {
            let row = Rect::from_min_size(controls.min, Vec2::new(controls.width(), 32.0));
            let mut ui = child(ui, row, Layout::left_to_right(Align::Center));
            match timeline {
                Some((tl, _)) if vod => self.movie_row(&mut ui, tl),
                Some((tl, window)) => self.timeshift_row(&mut ui, tl, window),
                None => seek_placeholder(&mut ui, !vod),
            }
        }
        let row = Rect::from_min_max(pos2(controls.left(), controls.bottom() - 52.0), controls.max);
        let mut row_ui = child(ui, row, Layout::left_to_right(Align::Center));
        self.control_row(&mut row_ui, ctx, timeline.map(|(tl, _)| tl));
        VideoSpot { rect: video, holes, radius: top as f32, round_bottom: false }
    }

    /// LIVE (or how far behind) / PAUSED, and the name, over the video's top left.
    fn video_badges(&self, ui: &egui::Ui, video: Rect, timeline: Option<(Timeline, f64)>) -> Vec<Rect> {
        let vod = self.is_vod();
        let behind = timeline.map_or(0.0, |(tl, _)| (tl.end - tl.pos).max(0.0));
        let paused = timeline.is_some_and(|(tl, _)| tl.paused);
        let painter = ui.painter();
        let mut holes = Vec::new();
        let mut x = video.left() + 16.0;
        let label = if paused {
            Some(("PAUSED".to_string(), theme::SURFACE))
        } else if vod {
            None
        } else if behind < LIVE_SLACK_SECS {
            Some(("LIVE".to_string(), theme::LIVE))
        } else {
            Some((format!("−{}", format_duration(behind)), theme::SURFACE))
        };
        if let Some((label, fill)) = label {
            let live = fill == theme::LIVE;
            let ink = if live { theme::BG } else { theme::TEXT };
            let galley = painter.layout_no_wrap(label, text::bold(12.0), ink);
            let dot = if live { 13.0 } else { 0.0 };
            let pill = Rect::from_min_size(pos2(x, video.top() + 16.0), Vec2::new(galley.size().x + 20.0 + dot, 26.0));
            painter.rect_filled(pill, 6, fill);
            if live {
                painter.circle_filled(pos2(pill.left() + 13.5, pill.center().y), 3.5, ink);
            }
            painter.galley(pos2(pill.left() + 10.0 + dot, pill.center().y - galley.size().y / 2.0), galley, ink);
            holes.push(pill);
            x = pill.right() + 8.0;
        }
        if let Some(now) = &self.now {
            let max = (video.right() - x - 40.0).min(420.0);
            let galley = theme::fit_text(painter, &now.title, text::semibold(12.0), theme::TEXT, max, 1);
            let name = Rect::from_min_size(pos2(x, video.top() + 16.0), Vec2::new(galley.size().x + 20.0, 26.0));
            painter.rect_filled(name, 6, theme::SURFACE);
            painter.galley(pos2(name.left() + 10.0, name.center().y - galley.size().y / 2.0), galley, theme::TEXT);
            holes.push(name);
        }
        holes
    }

    /// How far behind live, the buffer track and GO LIVE.
    fn timeshift_row(&mut self, ui: &mut egui::Ui, tl: Timeline, window: f64) {
        ui.spacing_mut().item_spacing.x = 14.0;
        let behind = (tl.end - tl.pos).max(0.0);
        let is_live = behind < LIVE_SLACK_SECS && !tl.paused;
        let shown = self.seek_drag.unwrap_or(behind);
        let label = if shown < LIVE_SLACK_SECS { "Live".to_string() } else { format!("−{}", format_duration(shown)) };
        ui.add_sized([56.0, 32.0], egui::Label::new(RichText::new(label).size(13.0).color(theme::MUTED)));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let live = theme::button(ui, Kind::Outline, None, "GO LIVE", None, 32.0, !is_live);
            if live.on_hover_text("Jump to live (End)").clicked() {
                self.go_live(&tl);
            }
            // Seconds relative to live: left = oldest buffered, right = live.
            let oldest = -(tl.end - tl.start).max(1.0) as f32;
            let mut value = -shown as f32;
            let resp = theme::track_slider(ui, &mut value, oldest..=0.0, ui.available_width()).on_hover_text(format!(
                "Buffered {} of {}",
                format_duration(tl.end - tl.start),
                format_duration(window)
            ));
            if resp.dragged() {
                self.seek_drag = Some(-value as f64);
            }
            if resp.drag_stopped() || resp.clicked() {
                self.seek_drag = None;
                self.seek_to(&tl, tl.end + value as f64);
            }
        });
    }

    /// Movies: time played, the seek track, time left.
    fn movie_row(&mut self, ui: &mut egui::Ui, tl: Timeline) {
        ui.spacing_mut().item_spacing.x = 14.0;
        let pos = self.seek_drag.unwrap_or(tl.pos);
        ui.add_sized([64.0, 32.0], egui::Label::new(RichText::new(format_duration(pos)).size(13.0).color(theme::MUTED)));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let left = format!("−{}", format_duration(tl.end - pos));
            ui.add_sized([72.0, 32.0], egui::Label::new(RichText::new(left).size(13.0).color(theme::MUTED)));
            let mut value = pos as f32;
            let resp = theme::track_slider(ui, &mut value, 0.0..=tl.end.max(1.0) as f32, ui.available_width());
            if resp.dragged() {
                self.seek_drag = Some(value as f64);
            }
            if resp.drag_stopped() || resp.clicked() {
                self.seek_drag = None;
                self.seek_to(&tl, value as f64);
            }
        });
    }

    /// Rewind, play/pause, forward, stop (and next episode); on the right
    /// volume, PiP and fullscreen.
    fn control_row(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, tl: Option<Timeline>) {
        ui.spacing_mut().item_spacing.x = 8.0;
        let vod = self.is_vod();
        let can_seek = tl.is_some();
        // Nothing to pause: show the play symbol.
        let paused = tl.is_none_or(|t| t.paused);
        let at_end = tl.is_none_or(|t| if vod { t.end - t.pos < SKIP_SECS } else { t.end - t.pos < LIVE_SLACK_SECS && !t.paused });
        let skip = format!("{SKIP_SECS:.0}s");

        let back = theme::button(ui, Kind::Soft, Some(Icon::Back), &skip, None, 44.0, can_seek);
        if back.on_hover_text("Rewind (Left arrow)").clicked() {
            if let Some(t) = tl {
                self.seek_to(&t, t.pos - SKIP_SECS);
            }
        }
        let tip = if paused { "Play (Space)" } else { "Pause (Space)" };
        if theme::play_button(ui, paused, can_seek).on_hover_text(tip).clicked() {
            if let Some(p) = &self.player {
                p.set_paused(!paused);
            }
        }
        let fwd = theme::button(ui, Kind::Soft, None, &skip, Some(Icon::Forward), 44.0, can_seek && !at_end);
        if fwd.on_hover_text("Forward (Right arrow)").clicked() {
            if let Some(t) = tl {
                self.seek_to(&t, t.pos + SKIP_SECS);
            }
        }
        let active = self.is_playing() || self.reconnect_at.is_some();
        if theme::button(ui, Kind::Soft, Some(Icon::Stop), "", None, 44.0, active).on_hover_text("Stop").clicked() {
            self.stop();
        }
        match self.now.as_ref().map(|n| &n.media) {
            Some(Media::Episode { .. }) => {
                for (icon, what, ep) in [
                    (Icon::Previous, "Previous episode", self.previous_episode()),
                    (Icon::Next, "Next episode", self.next_episode()),
                ] {
                    let resp = theme::button(ui, Kind::Soft, Some(icon), "", None, 44.0, ep.is_some());
                    let tip = ep.as_ref().map_or(what.to_string(), |(_, e)| format!("{what}: S{} E{} · {}", e.season, e.num, e.title));
                    if resp.on_hover_text(tip).on_disabled_hover_text(what).clicked() {
                        if let Some((series, ep)) = ep {
                            self.play_episode(&series, &ep, false);
                        }
                    }
                }
            }
            Some(Media::Movie { .. }) => {
                for (icon, what, step) in [(Icon::Previous, "Previous movie", -1), (Icon::Next, "Next movie", 1)] {
                    let movie = self.step_movie(step);
                    let resp = theme::button(ui, Kind::Soft, Some(icon), "", None, 44.0, movie.is_some());
                    let tip = movie.as_ref().map_or(what.to_string(), |(_, title)| format!("{what}: {title}"));
                    if resp.on_hover_text(tip).on_disabled_hover_text(what).clicked() {
                        if let Some((id, _)) = movie {
                            self.play_movie(&id, false);
                        }
                    }
                }
            }
            Some(Media::Live { .. } | Media::Custom) => {
                for (icon, tip, step) in [(Icon::Previous, "Previous channel (B)", -1), (Icon::Next, "Next channel (N)", 1)] {
                    if theme::button(ui, Kind::Soft, Some(icon), "", None, 44.0, true).on_hover_text(tip).clicked() {
                        self.switch_channel(step);
                    }
                }
            }
            _ => {}
        }

        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let fs = theme::button(ui, Kind::Ghost, Some(Icon::Fullscreen), "", None, 44.0, true);
            if fs.on_hover_text("Full screen (F11)").clicked() {
                self.unpreview();
                self.set_fullscreen(ctx, true);
            }
            let pip = theme::button(ui, Kind::Ghost, Some(Icon::Pip), "", None, 44.0, self.is_playing());
            if pip.on_hover_text("Picture in picture").clicked() {
                self.enter_pip(ctx);
            }
            self.volume_widgets(ui, 120.0, 44.0);
        });
    }

    /// The movie or episode playing, shown small in `rect` (a Continue
    /// watching tile, the series artwork): play/pause in the middle, a
    /// progress bar along the bottom, and a click elsewhere opens the big
    /// player. Returns where the video goes, if `rect` is wholly in view.
    pub(crate) fn mini_player(&mut self, ui: &mut egui::Ui, rect: Rect, radius: u8) -> Option<VideoSpot> {
        let tl = self.timeline().map(|(t, _)| t);
        let paused = tl.is_some_and(|t| t.paused);
        let video = Rect::from_min_max(rect.min, pos2(rect.right(), rect.bottom() - 4.0));
        ui.painter().rect_filled(video, CornerRadius { nw: radius, ne: radius, sw: 0, se: 0 }, Color32::BLACK);
        let resp = ui.interact(video, ui.id().with("mini_player"), Sense::click());
        let button = Rect::from_center_size(video.center(), Vec2::splat(48.0));
        let press = ui.interact(button, ui.id().with("mini_player_button"), Sense::click());
        let fill = if press.hovered() { theme::LINE_STRONG } else { theme::RAISED };
        // Square, so it fills the hole cut into the video exactly.
        ui.painter().rect(button, 12, fill, Stroke::new(1.5_f32, theme::ACCENT), StrokeKind::Inside);
        let (icon, nudge, tip) = if paused { (Icon::Play, 1.5, "Play") } else { (Icon::Pause, 0.0, "Pause") };
        icons::paint(ui.painter(), Rect::from_center_size(button.center() + Vec2::new(nudge, 0.0), Vec2::splat(18.0)), icon, theme::ACCENT_HOVER);
        let bar = Rect::from_min_max(pos2(rect.left(), rect.bottom() - 4.0), rect.max);
        theme::progress_bar(ui.painter(), bar, tl.map_or(0.0, |t| (t.pos / t.end.max(1.0)) as f32));
        if press.on_hover_text(tip).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            if let Some(p) = &self.player {
                p.set_paused(!paused);
            }
        } else if resp.on_hover_text("Open the player").on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            self.player_view = true;
        }
        ui.clip_rect().contains_rect(video).then(|| VideoSpot {
            rect: video,
            holes: vec![button],
            radius: radius as f32,
            round_bottom: false,
        })
    }

    /// Volume slider `slider_w` wide and the mute button left of it, for a
    /// right-to-left layout.
    pub(crate) fn volume_widgets(&mut self, ui: &mut egui::Ui, slider_w: f32, height: f32) {
        let vol = theme::track_slider(ui, &mut self.cfg.volume, 0.0..=100.0, slider_w)
            .on_hover_text(format!("Volume {:.0}%", self.cfg.volume));
        if vol.changed() {
            if let Some(p) = &self.player {
                p.set_volume(self.cfg.volume);
            }
        }
        if vol.drag_stopped() || vol.clicked() {
            self.save_config();
        }
        let (icon, tip) = if self.cfg.muted { (Icon::SpeakerMuted, "Unmute (M)") } else { (Icon::Speaker, "Mute (M)") };
        if theme::button(ui, Kind::Ghost, Some(icon), "", None, height, true).on_hover_text(tip).clicked() {
            self.toggle_mute();
        }
    }

    /// The big player over the Live, Movies or Series tab: a back button and
    /// the title, then the card.
    pub(crate) fn player_page(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) -> Option<VideoSpot> {
        let full = ui.available_rect_before_wrap();
        let bar = Rect::from_min_size(full.min, Vec2::new(full.width(), 46.0));
        let mut bar_ui = child(ui, bar, Layout::left_to_right(Align::Center));
        bar_ui.spacing_mut().item_spacing.x = 16.0;
        let back = match self.tab {
            Tab::Quick => "Back".to_string(),
            tab => format!("Back to {}", tab.label()),
        };
        if theme::button(&mut bar_ui, Kind::Outline, Some(Icon::ArrowLeft), &back, None, 44.0, true)
            .on_hover_text("Esc")
            .clicked()
        {
            self.player_view = false;
        }
        if let Some(now) = &self.now {
            bar_ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.add(egui::Label::new(RichText::new(text::display(&now.title)).font(text::bold(18.0)).color(theme::TEXT)).truncate());
                if !now.subtitle.is_empty() {
                    ui.add(egui::Label::new(RichText::new(text::display(&now.subtitle)).size(13.0).color(theme::MUTED)).truncate());
                }
            });
        }
        let card = Rect::from_min_max(pos2(full.left(), bar.bottom() + 16.0), full.max);
        // Keep the video 16:9 or narrower so the controls stay under it.
        let max_h = card.width() * 9.0 / 16.0 + self.controls_height();
        let card = Rect::from_min_size(card.min, Vec2::new(card.width(), card.height().min(max_h)));
        Some(self.player_card(ui, ctx, card, "Loading…"))
    }

    pub(crate) fn fullscreen_view(&mut self, ctx: &egui::Context) -> VideoSpot {
        egui::CentralPanel::default()
            .frame(egui::Frame::default().fill(Color32::BLACK))
            .show(ctx, |ui| {
                let rect = ui.available_rect_before_wrap();
                let resp = ui.allocate_rect(rect, Sense::click());
                if self.reconnect_at.is_some() {
                    video_message(ui, rect, "Reconnecting…");
                } else if !self.is_playing() {
                    video_message(ui, rect, "Nothing playing (Esc to go back)");
                }
                if resp.double_clicked() {
                    self.set_fullscreen(ctx, false);
                }
                VideoSpot { rect, holes: Vec::new(), radius: 0.0, round_bottom: false }
            })
            .inner
    }

    /// The picture-in-picture window: only the video. While the mouse is over
    /// it, a toolbar and a resize grip appear on top.
    pub(crate) fn pip_view(&mut self, ctx: &egui::Context) -> VideoSpot {
        egui::CentralPanel::default()
            .frame(egui::Frame::default().fill(Color32::BLACK))
            .show(ctx, |ui| {
                let rect = ui.max_rect();
                let spot = |holes| VideoSpot { rect, holes, radius: 0.0, round_bottom: false };
                let resp = ui.allocate_rect(rect, Sense::click_and_drag());
                if self.reconnect_at.is_some() {
                    video_message(ui, rect, "Reconnecting…");
                }
                if resp.double_clicked() {
                    self.exit_pip(ctx);
                } else if resp.drag_started() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                }
                let hovered = match &self.window_fit {
                    Some(fit) => fit.cursor_inside(),
                    None => ctx.input(|i| i.pointer.hover_pos()).is_some_and(|p| rect.contains(p)),
                };
                // Keep checking, so the bar hides soon after the mouse leaves.
                ctx.request_repaint_after(Duration::from_millis(100));
                if !hovered {
                    return spot(self.pip_channel_name(ui, rect));
                }

                let bar = Rect::from_min_size(rect.min, Vec2::new(rect.width(), PIP_TOOLBAR_HEIGHT));
                ui.painter().rect_filled(bar, 0.0, theme::SURFACE);
                let mut back = false;
                let mut hint: Option<(String, Rect)> = None;
                ui.scope_builder(
                    egui::UiBuilder::new().max_rect(bar.shrink2(Vec2::new(6.0, 2.0))).layout(Layout::right_to_left(Align::Center)),
                    |ui| {
                        // egui's tooltips would be hidden behind the video, so
                        // the hovered control's tooltip is drawn below instead.
                        let resp = icons::button(ui, Icon::ExitPip, "");
                        back = resp.clicked();
                        if resp.hovered() {
                            hint = Some(("Back to app (double-click / Esc)".to_string(), resp.rect));
                        }
                        let tip = if self.cfg.pip_on_top { "Always on top: on" } else { "Always on top: off" };
                        let resp = icons::toggle_button(ui, Icon::Pin, self.cfg.pip_on_top, "");
                        if resp.clicked() {
                            self.cfg.pip_on_top = !self.cfg.pip_on_top;
                            ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(self.pip_level()));
                            self.save_config();
                        }
                        if resp.hovered() {
                            hint = Some((tip.to_string(), resp.rect));
                        }
                        if let Some(h) = self.volume_controls(ui) {
                            hint = Some(h);
                        }
                        if let Some(now) = &self.now {
                            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                                ui.add(egui::Label::new(text::display(&now.title)).truncate());
                            });
                        }
                    },
                );

                let grip = Rect::from_min_size(rect.max - Vec2::splat(PIP_GRIP_SIZE), Vec2::splat(PIP_GRIP_SIZE));
                let grip_resp = ui.interact(grip, ui.id().with("pip_grip"), Sense::drag()).on_hover_cursor(egui::CursorIcon::ResizeSouthEast);
                if grip_resp.drag_started() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(egui::ResizeDirection::SouthEast));
                }
                ui.painter().rect_filled(grip, 0.0, theme::SURFACE);
                let stroke = Stroke::new(1.5_f32, theme::MUTED);
                for k in [4.0_f32, 9.0, 14.0] {
                    ui.painter().line_segment(
                        [pos2(grip.right() - k, grip.bottom() - 2.0), pos2(grip.right() - 2.0, grip.bottom() - k)],
                        stroke,
                    );
                }

                let mut holes = vec![bar, grip];
                if let Some((tip, anchor)) = hint {
                    holes.push(pip_tooltip(ctx, rect, &tip, anchor));
                }
                if back {
                    self.exit_pip(ctx);
                }
                spot(holes)
            })
            .inner
    }

    /// Short volume slider and mute button for the PiP bar (right-to-left
    /// layout). Returns the tooltip and rect of whichever is hovered.
    fn volume_controls(&mut self, ui: &mut egui::Ui) -> Option<(String, Rect)> {
        let mut hint = None;
        ui.scope(|ui| {
            ui.spacing_mut().slider_width = 70.0;
            let vol = ui.add(egui::Slider::new(&mut self.cfg.volume, 0.0..=100.0).show_value(false));
            if vol.changed() {
                if let Some(p) = &self.player {
                    p.set_volume(self.cfg.volume);
                }
            }
            if vol.drag_stopped() {
                self.save_config();
            }
            if vol.hovered() || vol.dragged() {
                hint = Some((format!("Volume {:.0}%", self.cfg.volume), vol.rect));
            }
        });
        let (icon, tip) = if self.cfg.muted { (Icon::SpeakerMuted, "Unmute (M)") } else { (Icon::Speaker, "Mute (M)") };
        let mute = icons::button(ui, icon, "");
        if mute.clicked() {
            self.toggle_mute();
        }
        if mute.hovered() {
            hint = Some((tip.to_string(), mute.rect));
        }
        hint
    }

    /// Right after a channel switch, shows the name across the top of the
    /// PiP window. Returns the strip the video must leave free.
    fn pip_channel_name(&self, ui: &mut egui::Ui, rect: Rect) -> Vec<Rect> {
        let (Some(started), Some(now)) = (self.channel_started, &self.now) else { return Vec::new() };
        let left = CHANNEL_NAME_SHOWN.saturating_sub(started.elapsed());
        if left.is_zero() {
            return Vec::new();
        }
        ui.ctx().request_repaint_after(left);
        let bar = Rect::from_min_size(rect.min, Vec2::new(rect.width(), PIP_TOOLBAR_HEIGHT));
        ui.painter().rect_filled(bar, 0.0, theme::SURFACE);
        let name = text::display(&now.title).into_owned();
        let galley = ui.painter().layout(name, FontId::proportional(16.0), theme::TEXT, bar.width() - 16.0);
        let pos = pos2(bar.center().x - galley.size().x / 2.0, bar.center().y - galley.size().y / 2.0);
        ui.painter().with_clip_rect(bar).galley(pos, galley, theme::TEXT);
        vec![bar]
    }
}

/// The seek row with nothing to seek yet (loading or stopped): same layout,
/// nothing to click.
fn seek_placeholder(ui: &mut egui::Ui, live: bool) {
    ui.spacing_mut().item_spacing.x = 14.0;
    let label = if live { "Live" } else { "0:00" };
    ui.add_sized([56.0, 32.0], egui::Label::new(RichText::new(label).size(13.0).color(theme::DISABLED)));
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        if live {
            theme::button(ui, Kind::Outline, None, "GO LIVE", None, 32.0, false);
        }
        let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width().max(40.0), 24.0), Sense::hover());
        let track = Rect::from_center_size(rect.center(), Vec2::new(rect.width() - 14.0, 4.0));
        ui.painter().rect_filled(track, 2, theme::LINE_STRONG);
    });
}

/// Grey text in the middle of the video area, shown when there is no video.
pub fn video_message(ui: &egui::Ui, rect: Rect, text: &str) {
    ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, text, FontId::proportional(15.0), theme::MUTED);
}

/// Draws a tooltip under `anchor`, kept inside `bounds`, and returns its rect
/// (the PiP video must leave it free, or it would cover the tooltip).
fn pip_tooltip(ctx: &egui::Context, bounds: Rect, text: &str, anchor: Rect) -> Rect {
    let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("pip_tip")));
    let visuals = ctx.style().visuals.clone();
    let galley = painter.layout_no_wrap(text.to_string(), FontId::proportional(13.0), visuals.text_color());
    let size = galley.size() + Vec2::new(12.0, 8.0);
    let x = (anchor.center().x - size.x / 2.0).clamp(bounds.left() + 2.0, (bounds.right() - size.x - 2.0).max(bounds.left()));
    let tip = Rect::from_min_size(pos2(x, anchor.bottom() + 6.0), size);
    painter.rect(tip, 4.0, visuals.window_fill, visuals.window_stroke, StrokeKind::Inside);
    painter.galley(tip.min + Vec2::new(6.0, 4.0), galley, visuals.text_color());
    tip
}
