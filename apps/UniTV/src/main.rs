#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod config;
mod icons;
mod player;
mod relay;
mod text;
mod theme;
mod window_fit;
mod xtream;

use config::{Channel, Config, MAX_TIMESHIFT_MINUTES};
use eframe::egui::{self, pos2, Align, Align2, Color32, CornerRadius, FontId, Layout, Rect, RichText, Sense, Stroke, StrokeKind, UiBuilder, Vec2};
use icons::Icon;
use player::{Player, Timeline};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};
use theme::Kind;
use xtream::Catalog;

/// Channels shown as quick switch tiles, played with keys 1–8.
const QUICK_SWITCH_COUNT: usize = 8;
const QUICK_KEYS: [egui::Key; QUICK_SWITCH_COUNT] = [
    egui::Key::Num1,
    egui::Key::Num2,
    egui::Key::Num3,
    egui::Key::Num4,
    egui::Key::Num5,
    egui::Key::Num6,
    egui::Key::Num7,
    egui::Key::Num8,
];
/// Corner radius of the player card (the video's top corners follow it).
const CARD_RADIUS: u8 = 14;
/// Channel grid: tiles per row, rows in view (more scroll), tile height, gap.
const GRID_COLS: usize = 8;
const GRID_ROWS: usize = 3;
const TILE_HEIGHT: f32 = 76.0;
const GRID_GAP: f32 = 10.0;
/// Seconds jumped by the rewind / forward buttons and arrow keys.
const SKIP_SECS: f64 = 30.0;
/// Within this many seconds of the newest buffered moment counts as live.
const LIVE_SLACK_SECS: f64 = 4.0;
const MIN_WINDOW_SIZE: Vec2 = Vec2::new(640.0, 400.0);
/// Picture-in-picture window size (points) and its gap to the screen edge (pixels).
const PIP_SIZE: Vec2 = Vec2::new(426.0, 240.0);
const PIP_MARGIN_PX: i32 = 24;
const PIP_TOOLBAR_HEIGHT: f32 = 30.0;
const PIP_GRIP_SIZE: f32 = 18.0;
/// How long PiP shows the channel name after switching channel.
const CHANNEL_NAME_SHOWN: Duration = Duration::from_secs(2);
const RECONNECT_DELAY: Duration = relay::RETRY_DELAY;

fn main() -> eframe::Result<()> {
    player::remove_stale_caches();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("UNITV")
            .with_icon(eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png")).expect("valid app icon"))
            .with_inner_size([1280.0, 860.0])
            .with_min_inner_size(MIN_WINDOW_SIZE),
        ..Default::default()
    };
    eframe::run_native(
        "UNITV",
        options,
        Box::new(|cc| Ok(Box::new(App::new(cc)))),
    )
}

/// Header logo height in points (including its glow).
const LOGO_HEIGHT: f32 = 52.0;

fn load_logo(ctx: &egui::Context) -> egui::TextureHandle {
    let png = eframe::icon_data::from_png_bytes(include_bytes!("../assets/logo.png")).expect("valid logo");
    let size = [png.width as usize, png.height as usize];
    let image = egui::ColorImage::from_rgba_unmultiplied(size, &png.rgba);
    ctx.load_texture("logo", image, egui::TextureOptions::LINEAR)
}

#[derive(Default)]
struct SettingsDraft {
    server: String,
    username: String,
    password: String,
    stream_format: String,
    timeshift_minutes: u32,
}

struct Editor {
    /// The channel being edited, or `None` when adding a new one.
    index: Option<usize>,
    name: String,
    stream_id: String,
    custom_url: String,
    use_custom: bool,
    search: String,
    category: String,
}

/// Picture-in-picture: the main window shrunk to a borderless video-only window.
struct Pip {
    /// Where the window was before, to go back to.
    placement: Option<windows_sys::Win32::UI::WindowsAndMessaging::WINDOWPLACEMENT>,
    /// Move/resize next frame, once the smaller minimum size has been applied.
    place_pending: bool,
}

enum ChannelAction {
    Play(usize),
    Edit(usize),
    Add,
    Remove(usize),
    /// Swap the channel at the first position with the second.
    Swap(usize, usize),
}

struct App {
    cfg: Config,
    player: Option<Player>,
    catalog: Option<Catalog>,
    fetch_rx: Option<Receiver<Result<Catalog, String>>>,
    status: String,
    settings: Option<SettingsDraft>,
    editor: Option<Editor>,
    /// Index into `cfg.channels` of the channel playing.
    playing: Option<usize>,
    /// The channel last picked; the arrow keys move on from it.
    cursor: Option<usize>,
    /// Scroll the channel grid so the cursor's tile is visible.
    scroll_to_cursor: bool,
    /// Text in the header's search box; filters the channel grid.
    search: String,
    /// The UNITV wordmark shown in the header.
    logo: egui::TextureHandle,
    fullscreen: bool,
    /// Keeps the window on screen when moved to a monitor with a different DPI.
    window_fit: Option<window_fit::WindowFit>,
    /// Timeshift slider value (seconds behind live) while it is being dragged.
    seek_drag: Option<f64>,
    pip: Option<Pip>,
    /// When the current channel started, to briefly show its name in PiP.
    channel_started: Option<Instant>,
    /// When to try `playing` again after it got disconnected.
    reconnect_at: Option<Instant>,
    /// The current stream is an automatic retry, so it keeps retrying even if
    /// the server refuses it (it may just still be down).
    reconnecting: bool,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::apply(&cc.egui_ctx);
        text::install_fonts(&cc.egui_ctx);
        let cfg = Config::load();
        let mut app = Self {
            cfg,
            player: None,
            catalog: None,
            fetch_rx: None,
            status: String::new(),
            settings: None,
            editor: None,
            playing: None,
            cursor: None,
            scroll_to_cursor: false,
            search: String::new(),
            logo: load_logo(&cc.egui_ctx),
            fullscreen: false,
            window_fit: None,
            seek_drag: None,
            pip: None,
            channel_started: None,
            reconnect_at: None,
            reconnecting: false,
        };
        if app.cfg.has_credentials() {
            app.start_fetch(&cc.egui_ctx);
        } else {
            app.open_settings();
            app.status = "Enter your IPTV server details to get started.".into();
        }
        app
    }

    fn start_fetch(&mut self, ctx: &egui::Context) {
        let (tx, rx) = mpsc::channel();
        let (server, user, pass) = (
            self.cfg.server.clone(),
            self.cfg.username.clone(),
            self.cfg.password.clone(),
        );
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(xtream::fetch_catalog(&server, &user, &pass));
            ctx.request_repaint();
        });
        self.fetch_rx = Some(rx);
        self.status = "Connecting…".into();
    }

    fn poll_fetch(&mut self) {
        let Some(rx) = &self.fetch_rx else { return };
        if let Ok(result) = rx.try_recv() {
            self.fetch_rx = None;
            match result {
                Ok(catalog) => {
                    self.status = catalog.summary.clone();
                    self.catalog = Some(catalog);
                }
                Err(e) => self.status = e,
            }
        }
    }

    fn open_settings(&mut self) {
        self.settings = Some(SettingsDraft {
            server: self.cfg.server.clone(),
            username: self.cfg.username.clone(),
            password: self.cfg.password.clone(),
            stream_format: self.cfg.stream_format.clone(),
            timeshift_minutes: self.cfg.timeshift_minutes,
        });
    }

    fn open_editor(&mut self, index: Option<usize>) {
        let ch = index.and_then(|i| self.cfg.channels.get(i)).cloned().unwrap_or_default();
        self.editor = Some(Editor {
            index,
            use_custom: !ch.custom_url.is_empty(),
            name: ch.name,
            stream_id: ch.stream_id,
            custom_url: ch.custom_url,
            search: String::new(),
            category: String::new(),
        });
    }

    fn save_config(&mut self) {
        if let Err(e) = self.cfg.save() {
            self.status = format!("Could not save settings: {e}");
        }
    }

    fn playing_channel(&self) -> Option<&Channel> {
        self.playing.and_then(|i| self.cfg.channels.get(i))
    }

    fn play_channel(&mut self, index: usize) {
        self.reconnect_at = None;
        self.reconnecting = false;
        let Some(ch) = self.cfg.channels.get(index).cloned() else { return };
        let Some(player) = &mut self.player else { return };
        let url = self.cfg.stream_url(&ch);
        match player.play(&url, &ch.name, self.cfg.volume, self.cfg.muted, self.cfg.timeshift_minutes) {
            Ok(()) => {
                self.playing = Some(index);
                self.cursor = Some(index);
                self.scroll_to_cursor = true;
                self.channel_started = Some(Instant::now());
                self.status = format!("Playing {}", ch.name);
            }
            Err(e) => {
                self.playing = None;
                self.status = e;
            }
        }
    }

    fn stop(&mut self) {
        if let Some(p) = &mut self.player {
            p.stop();
        }
        self.playing = None;
        self.reconnect_at = None;
        self.reconnecting = false;
    }

    /// Handles mpv exiting by itself: a channel that dropped is retried after
    /// a delay, until it plays again or the user stops or changes channel.
    fn on_player_exit(&mut self, exit: player::Exit) {
        if exit.never_opened && !self.reconnecting {
            self.status = exit.message;
            self.playing = None;
            return;
        }
        self.reconnecting = true;
        self.reconnect_at = Some(Instant::now() + RECONNECT_DELAY);
        self.status = format!("Disconnected. Trying again in {} seconds…", RECONNECT_DELAY.as_secs());
    }

    fn poll_reconnect(&mut self) {
        let due = self.reconnect_at.is_some_and(|at| Instant::now() >= at);
        if let Some(index) = self.playing.filter(|_| due) {
            self.play_channel(index);
            self.reconnecting = true;
        }
    }

    fn set_fullscreen(&mut self, ctx: &egui::Context, on: bool) {
        self.fullscreen = on;
        ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(on));
    }

    fn enter_pip(&mut self, ctx: &egui::Context) {
        let dialog_open = self.settings.is_some() || self.editor.is_some();
        if self.pip.is_some() || self.fullscreen || dialog_open || !self.is_playing() {
            return;
        }
        let placement = self.window_fit.as_ref().and_then(|f| f.placement());
        ctx.send_viewport_cmd(egui::ViewportCommand::MinInnerSize(Vec2::new(160.0, 90.0)));
        ctx.send_viewport_cmd(egui::ViewportCommand::Decorations(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(self.pip_level()));
        window_fit::set_edge_resize(true);
        self.pip = Some(Pip { placement, place_pending: true });
    }

    fn exit_pip(&mut self, ctx: &egui::Context) {
        self.remember_pip_place();
        let Some(pip) = self.pip.take() else { return };
        window_fit::set_edge_resize(false);
        if let (Some(fit), Some(wp)) = (&self.window_fit, &pip.placement) {
            fit.restore_placement(wp);
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(egui::WindowLevel::Normal));
        ctx.send_viewport_cmd(egui::ViewportCommand::Decorations(true));
        ctx.send_viewport_cmd(egui::ViewportCommand::MinInnerSize(MIN_WINDOW_SIZE));
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
    }

    /// Save where the PiP window is, to reopen it there on the same screen.
    fn remember_pip_place(&mut self) {
        if self.pip.as_ref().is_none_or(|p| p.place_pending) {
            return;
        }
        if let Some(place) = self.window_fit.as_ref().and_then(|f| f.place()) {
            self.cfg.pip_place = Some(place);
            self.save_config();
        }
    }

    /// Play the next (`step` = 1) or previous (-1) channel, wrapping around.
    fn switch_channel(&mut self, step: isize) {
        let n = self.cfg.channels.len() as isize;
        if n == 0 {
            return;
        }
        let from = self.playing.map_or(if step > 0 { -1 } else { 0 }, |i| i as isize);
        self.play_channel((from + step).rem_euclid(n) as usize);
    }

    fn pip_level(&self) -> egui::WindowLevel {
        if self.cfg.pip_on_top {
            egui::WindowLevel::AlwaysOnTop
        } else {
            egui::WindowLevel::Normal
        }
    }

    fn is_playing(&self) -> bool {
        self.player.as_ref().is_some_and(|p| p.is_playing())
    }

    // ---------- UI pieces ----------

    /// Logo, channel search, status, Reload and Settings.
    fn header(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("header")
            .frame(egui::Frame::new().fill(theme::SURFACE).inner_margin(egui::Margin::symmetric(20, 10)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    // The image has room for its glow around the letters; let
                    // that spill into the header's margins.
                    let size = self.logo.size_vec2() * (LOGO_HEIGHT / self.logo.size_vec2().y);
                    let (spot, _) = ui.allocate_exact_size(Vec2::new(size.x * 0.84, 32.0), Sense::hover());
                    let logo = Rect::from_center_size(spot.center(), size);
                    let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
                    ui.painter().with_clip_rect(ui.clip_rect().expand(20.0)).image(self.logo.id(), logo, uv, Color32::WHITE);
                    ui.add_space(14.0);
                    let search_width = (ui.available_width() - 330.0).clamp(160.0, 440.0);
                    self.search_box(ui, search_width);

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if theme::button(ui, Kind::Outline, Some(Icon::Sliders), "", None, 44.0, true)
                            .on_hover_text("Settings")
                            .clicked()
                        {
                            self.open_settings();
                        }
                        let can_reload = self.fetch_rx.is_none() && self.cfg.has_credentials();
                        let reload =
                            theme::button(ui, Kind::Outline, Some(Icon::Reload), "Reload channels", None, 44.0, can_reload);
                        if reload.clicked() {
                            self.start_fetch(ctx);
                        }
                        if self.fetch_rx.is_some() {
                            ui.spinner();
                        }
                        let (status, color) = if self.player.as_ref().is_some_and(Player::stream_lost) {
                            let secs = RECONNECT_DELAY.as_secs();
                            (format!("Disconnected. Trying again every {secs} seconds, recording kept…"), theme::LIVE)
                        } else {
                            (text::display(&self.status).into_owned(), theme::MUTED)
                        };
                        ui.add(egui::Label::new(RichText::new(status).size(13.0).color(color)).truncate());
                    });
                });
            });
    }

    fn search_box(&mut self, ui: &mut egui::Ui, width: f32) {
        let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 44.0), Sense::hover());
        let id = egui::Id::new("channel_search");
        let focused = ui.memory(|m| m.has_focus(id));
        let border = if focused { theme::ACCENT } else { theme::LINE_STRONG };
        ui.painter().rect(rect, 10, theme::BG, Stroke::new(1.0_f32, border), StrokeKind::Inside);
        let icon = Rect::from_center_size(pos2(rect.left() + 22.0, rect.center().y), Vec2::splat(16.0));
        icons::paint(ui.painter(), icon, Icon::Search, theme::MUTED);
        // A child Ui, so the field doesn't move the header's layout cursor.
        let field = Rect::from_min_max(pos2(rect.left() + 40.0, rect.top()), pos2(rect.right() - 12.0, rect.bottom()));
        let mut child = ui.new_child(UiBuilder::new().max_rect(field).layout(Layout::left_to_right(Align::Center)));
        child.add(
            egui::TextEdit::singleline(&mut self.search)
                .id(id)
                .frame(false)
                .hint_text(RichText::new("Search channels").color(theme::MUTED))
                .font(text::regular(14.0))
                .text_color(theme::TEXT)
                .desired_width(field.width()),
        );
    }

    /// Volume slider and mute button, for a right-to-left layout. In PiP the
    /// slider is short and, instead of showing tooltips, this returns the
    /// tooltip and rect of whichever control is hovered.
    fn volume_controls(&mut self, ui: &mut egui::Ui, pip: bool) -> Option<(String, Rect)> {
        let mut hint = None;
        ui.scope(|ui| {
            if pip {
                ui.spacing_mut().slider_width = 70.0;
            }
            let mut vol =
                ui.add(egui::Slider::new(&mut self.cfg.volume, 0.0..=100.0).show_value(false));
            if !pip {
                vol = vol.on_hover_text(format!("Volume {:.0}%", self.cfg.volume));
            }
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
        let (icon, tip) = if self.cfg.muted {
            (Icon::SpeakerMuted, "Unmute (M)")
        } else {
            (Icon::Speaker, "Mute (M)")
        };
        let mute = icons::button(ui, icon, if pip { "" } else { tip });
        if mute.clicked() {
            self.toggle_mute();
        }
        if mute.hovered() {
            hint = Some((tip.to_string(), mute.rect));
        }
        hint
    }

    fn toggle_mute(&mut self) {
        self.cfg.muted = !self.cfg.muted;
        if let Some(p) = &self.player {
            p.set_muted(self.cfg.muted);
        }
        self.save_config();
    }

    /// Current timeshift state, if the playing channel is being buffered.
    fn timeline(&self) -> Option<(Timeline, f64)> {
        let p = self.player.as_ref().filter(|p| p.is_playing() && p.timeshift_secs() > 0.0)?;
        let mut tl = p.timeline()?;
        // Only offer the configured window even if mpv holds a bit more.
        tl.start = tl.start.max(tl.end - p.timeshift_secs());
        Some((tl, p.timeshift_secs()))
    }

    /// Seek to `t` (stream time), kept inside the buffered window.
    fn seek_to(&mut self, tl: &Timeline, t: f64) {
        let Some(p) = &self.player else { return };
        let live = tl.end - 1.0;
        p.seek_to(t.clamp(tl.start, live.max(tl.start)));
    }

    fn go_live(&mut self, tl: &Timeline) {
        self.seek_to(tl, tl.end);
        if let Some(p) = &self.player {
            p.set_paused(false);
        }
    }

    /// Keyboard shortcuts. In the main window and PiP the arrow keys switch to
    /// the neighbouring channel tile; Shift+Left/Right (or plain Left/Right in
    /// fullscreen) rewind and forward.
    fn player_shortcuts(&mut self, ctx: &egui::Context) {
        if ctx.wants_keyboard_input() {
            return;
        }
        let (space, left, right, up, down, end, m, n, b, shift) = ctx.input(|i| {
            (
                i.key_pressed(egui::Key::Space),
                i.key_pressed(egui::Key::ArrowLeft),
                i.key_pressed(egui::Key::ArrowRight),
                i.key_pressed(egui::Key::ArrowUp),
                i.key_pressed(egui::Key::ArrowDown),
                i.key_pressed(egui::Key::End),
                i.key_pressed(egui::Key::M),
                i.key_pressed(egui::Key::N),
                i.key_pressed(egui::Key::B),
                i.modifiers.shift,
            )
        });
        if m {
            self.toggle_mute();
        }
        if n || b {
            self.switch_channel(if n { 1 } else { -1 });
            return;
        }
        let arrows_switch = !self.fullscreen;
        if arrows_switch && !shift && (left || right || up || down) {
            let cols = GRID_COLS as isize;
            self.move_cursor(if left { -1 } else if right { 1 } else if up { -cols } else { cols });
            return;
        }
        let digit = ctx.input(|i| QUICK_KEYS.iter().position(|k| i.key_pressed(*k)));
        if let Some(i) = digit.filter(|&i| i < self.cfg.channels.len()) {
            self.play_channel(i);
            return;
        }
        let Some((tl, _)) = self.timeline() else { return };
        if space {
            if let Some(p) = &self.player {
                p.set_paused(!tl.paused);
            }
        }
        if left {
            self.seek_to(&tl, tl.pos - SKIP_SECS);
        }
        if right {
            self.seek_to(&tl, tl.pos + SKIP_SECS);
        }
        if end {
            self.go_live(&tl);
        }
    }

    /// The main window's middle: the player card (video, timeshift bar,
    /// controls) and the channel grid under it. Returns the video rect and
    /// the parts of it the video must leave free for the badges.
    fn main_view(&mut self, ctx: &egui::Context) -> (Rect, Vec<Rect>) {
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(theme::BG).inner_margin(20))
            .show(ctx, |ui| {
                let full = ui.available_rect_before_wrap();
                let w = full.width();
                let timeline = self.timeline();
                if timeline.is_none() {
                    self.seek_drag = None;
                }
                // The timeshift row keeps its place while a channel loads (or
                // nothing plays), so switching doesn't shift the grid.
                let show_timeshift = timeline.is_some() || self.cfg.timeshift_minutes > 0;
                let controls_h = if show_timeshift { 14.0 + 32.0 + 14.0 + 52.0 + 16.0 } else { 14.0 + 52.0 + 16.0 };
                // Three rows of tiles in view; on short windows the grid gives
                // up rows (down to one) before the video gets very small.
                let rows_h = GRID_ROWS as f32 * (TILE_HEIGHT + GRID_GAP) - GRID_GAP;
                let room = full.height() - controls_h - 20.0;
                let grid_h = rows_h.min(room - 160.0).max(TILE_HEIGHT);
                let video_h = (room - grid_h).min(w * 9.0 / 16.0).max(60.0);

                let card = Rect::from_min_size(full.min, Vec2::new(w, video_h + controls_h));
                ui.painter().rect(card, CARD_RADIUS, theme::CARD, Stroke::new(1.0_f32, theme::LINE), StrokeKind::Inside);
                let video = Rect::from_min_size(card.min + Vec2::splat(1.0), Vec2::new(w - 2.0, video_h - 1.0));
                let top = CARD_RADIUS - 1;
                let radius = CornerRadius { nw: top, ne: top, sw: 0, se: 0 };
                ui.painter().rect_filled(video, radius, Color32::BLACK);
                if self.reconnect_at.is_some() {
                    video_message(ui, video, "Reconnecting…");
                } else if !self.is_playing() {
                    video_message(ui, video, "Pick a channel below");
                }
                if ui.interact(video, ui.id().with("video"), Sense::click()).double_clicked() {
                    self.set_fullscreen(ctx, true);
                }
                let holes = if self.is_playing() { self.video_badges(ui, video, timeline) } else { Vec::new() };

                let controls = Rect::from_min_max(
                    pos2(card.left() + 18.0, video.bottom() + 14.0),
                    pos2(card.right() - 18.0, card.bottom() - 16.0),
                );
                if show_timeshift {
                    let row = Rect::from_min_size(controls.min, Vec2::new(controls.width(), 32.0));
                    let mut ui = ui.new_child(UiBuilder::new().max_rect(row).layout(Layout::left_to_right(Align::Center)));
                    match timeline {
                        Some((tl, window)) => self.timeshift_row(&mut ui, tl, window),
                        None => timeshift_placeholder(&mut ui),
                    }
                }
                let row = Rect::from_min_max(pos2(controls.left(), controls.bottom() - 52.0), controls.max);
                let mut row_ui = ui.new_child(UiBuilder::new().max_rect(row).layout(Layout::left_to_right(Align::Center)));
                self.control_row(&mut row_ui, ctx, timeline.map(|(tl, _)| tl));

                let grid = Rect::from_min_size(pos2(full.left(), card.bottom() + 20.0), Vec2::new(w, grid_h));
                self.channel_grid(ui, grid);
                (video, holes)
            })
            .inner
    }

    /// LIVE (or how far behind) and channel name, over the video's top left.
    fn video_badges(&self, ui: &egui::Ui, video: Rect, timeline: Option<(Timeline, f64)>) -> Vec<Rect> {
        let behind = timeline.map_or(0.0, |(tl, _)| (tl.end - tl.pos).max(0.0));
        let paused = timeline.is_some_and(|(tl, _)| tl.paused);
        let (label, fill) = if paused {
            ("PAUSED".to_string(), theme::RAISED)
        } else if behind < LIVE_SLACK_SECS {
            ("LIVE".to_string(), theme::LIVE)
        } else {
            (format!("−{}", format_duration(behind)), theme::RAISED)
        };
        let live = fill == theme::LIVE;
        let painter = ui.painter();
        let galley = painter.layout_no_wrap(label, text::bold(12.0), Color32::WHITE);
        let dot = if live { 13.0 } else { 0.0 };
        let pill = Rect::from_min_size(
            video.min + Vec2::splat(16.0),
            Vec2::new(galley.size().x + 20.0 + dot, 26.0),
        );
        painter.rect_filled(pill, 13, fill);
        if live {
            painter.circle_filled(pos2(pill.left() + 13.5, pill.center().y), 3.5, Color32::WHITE);
        }
        painter.galley(pos2(pill.left() + 10.0 + dot, pill.center().y - galley.size().y / 2.0), galley, Color32::WHITE);
        let mut holes = vec![pill];

        if let Some(ch) = self.playing_channel() {
            let max = (video.width() - pill.width() - 56.0).min(360.0);
            let galley = theme::fit_text(painter, &ch.name, text::semibold(12.0), theme::TEXT, max, 1);
            let name = Rect::from_min_size(
                pos2(pill.right() + 8.0, pill.top()),
                Vec2::new(galley.size().x + 20.0, pill.height()),
            );
            painter.rect_filled(name, 13, theme::BG);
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

    /// Rewind, play/pause, forward, stop; on the right volume, PiP and fullscreen.
    fn control_row(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, tl: Option<Timeline>) {
        ui.spacing_mut().item_spacing.x = 8.0;
        let can_seek = tl.is_some();
        let paused = tl.is_some_and(|t| t.paused);
        let at_live = tl.is_none_or(|t| t.end - t.pos < LIVE_SLACK_SECS && !t.paused);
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
        let fwd = theme::button(ui, Kind::Soft, None, &skip, Some(Icon::Forward), 44.0, can_seek && !at_live);
        if fwd.on_hover_text("Forward (Right arrow)").clicked() {
            if let Some(t) = tl {
                self.seek_to(&t, t.pos + SKIP_SECS);
            }
        }
        let active = self.is_playing() || self.reconnect_at.is_some();
        if theme::button(ui, Kind::Soft, Some(Icon::Stop), "", None, 44.0, active).on_hover_text("Stop").clicked() {
            self.stop();
        }

        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let fs = theme::button(ui, Kind::Ghost, Some(Icon::Fullscreen), "", None, 44.0, true);
            if fs.on_hover_text("Full screen (F11)").clicked() {
                self.set_fullscreen(ctx, true);
            }
            let pip = theme::button(ui, Kind::Ghost, Some(Icon::Pip), "", None, 44.0, self.is_playing());
            if pip.on_hover_text("Picture in picture").clicked() {
                self.enter_pip(ctx);
            }
            let vol = theme::track_slider(ui, &mut self.cfg.volume, 0.0..=100.0, 120.0)
                .on_hover_text(format!("Volume {:.0}%", self.cfg.volume));
            if vol.changed() {
                if let Some(p) = &self.player {
                    p.set_volume(self.cfg.volume);
                }
            }
            if vol.drag_stopped() || vol.clicked() {
                self.save_config();
            }
            let (icon, tip) = if self.cfg.muted {
                (Icon::SpeakerMuted, "Unmute (M)")
            } else {
                (Icon::Speaker, "Mute (M)")
            };
            if theme::button(ui, Kind::Ghost, Some(icon), "", None, 44.0, true).on_hover_text(tip).clicked() {
                self.toggle_mute();
            }
        });
    }

    /// Paints the fullscreen video area and returns its rect (where the mpv window goes).
    fn video_area(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) -> Rect {
        let rect = ui.available_rect_before_wrap();
        let resp = ui.allocate_rect(rect, Sense::click());
        ui.painter().rect_filled(rect, 4.0, Color32::BLACK);
        if self.reconnect_at.is_some() {
            video_message(ui, rect, "Reconnecting…");
        } else if !self.is_playing() {
            video_message(ui, rect, "Pick a channel below");
        }
        if resp.double_clicked() {
            self.set_fullscreen(ctx, !self.fullscreen);
        }
        rect
    }

    /// The picture-in-picture window: only the video. While the mouse is over
    /// it, a toolbar and a resize grip appear on top. Returns the video rect
    /// and the parts of it the video must leave free for those.
    fn pip_view(&mut self, ctx: &egui::Context) -> (Rect, Vec<Rect>) {
        egui::CentralPanel::default()
            .frame(egui::Frame::default().fill(Color32::BLACK))
            .show(ctx, |ui| {
                let rect = ui.max_rect();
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
                    return (rect, self.pip_channel_name(ui, rect));
                }

                let bar = Rect::from_min_size(rect.min, Vec2::new(rect.width(), PIP_TOOLBAR_HEIGHT));
                ui.painter().rect_filled(bar, 0.0, Color32::from_gray(24));
                let mut back = false;
                let mut hint: Option<(String, Rect)> = None;
                ui.scope_builder(
                    egui::UiBuilder::new()
                        .max_rect(bar.shrink2(Vec2::new(6.0, 2.0)))
                        .layout(egui::Layout::right_to_left(egui::Align::Center)),
                    |ui| {
                        // egui's tooltips would be hidden behind the video, so
                        // the hovered control's tooltip is drawn below instead.
                        let tip = "Back to app (double-click / Esc)";
                        let resp = icons::button(ui, Icon::ExitPip, "");
                        back = resp.clicked();
                        if resp.hovered() {
                            hint = Some((tip.to_string(), resp.rect));
                        }
                        let tip = if self.cfg.pip_on_top {
                            "Always on top: on"
                        } else {
                            "Always on top: off"
                        };
                        let resp = icons::toggle_button(ui, Icon::Pin, self.cfg.pip_on_top, "");
                        if resp.clicked() {
                            self.cfg.pip_on_top = !self.cfg.pip_on_top;
                            ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(self.pip_level()));
                            self.save_config();
                        }
                        if resp.hovered() {
                            hint = Some((tip.to_string(), resp.rect));
                        }
                        if let Some(h) = self.volume_controls(ui, true) {
                            hint = Some(h);
                        }
                        if let Some(ch) = self.playing_channel() {
                            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                ui.add(egui::Label::new(text::display(&ch.name)).truncate());
                            });
                        }
                    },
                );

                let grip = Rect::from_min_size(rect.max - Vec2::splat(PIP_GRIP_SIZE), Vec2::splat(PIP_GRIP_SIZE));
                let grip_resp = ui
                    .interact(grip, ui.id().with("pip_grip"), Sense::drag())
                    .on_hover_cursor(egui::CursorIcon::ResizeSouthEast);
                if grip_resp.drag_started() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(
                        egui::ResizeDirection::SouthEast,
                    ));
                }
                ui.painter().rect_filled(grip, 0.0, Color32::from_gray(24));
                let stroke = egui::Stroke::new(1.5_f32, Color32::from_gray(170));
                for k in [4.0_f32, 9.0, 14.0] {
                    ui.painter().line_segment(
                        [
                            egui::pos2(grip.right() - k, grip.bottom() - 2.0),
                            egui::pos2(grip.right() - 2.0, grip.bottom() - k),
                        ],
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
                (rect, holes)
            })
            .inner
    }

    /// Right after a channel switch, shows the channel name across the top of
    /// the PiP window. Returns the strip the video must leave free.
    fn pip_channel_name(&self, ui: &mut egui::Ui, rect: Rect) -> Vec<Rect> {
        let Some(started) = self.channel_started else { return Vec::new() };
        let left = CHANNEL_NAME_SHOWN.saturating_sub(started.elapsed());
        let Some(ch) = self.playing_channel() else {
            return Vec::new();
        };
        if left.is_zero() {
            return Vec::new();
        }
        ui.ctx().request_repaint_after(left);
        let bar = Rect::from_min_size(rect.min, Vec2::new(rect.width(), PIP_TOOLBAR_HEIGHT));
        ui.painter().rect_filled(bar, 0.0, Color32::from_gray(24));
        let font = FontId::proportional(16.0);
        let name = text::display(&ch.name).into_owned();
        let galley = ui.painter().layout(name, font, Color32::WHITE, bar.width() - 16.0);
        let pos = egui::pos2(bar.center().x - galley.size().x / 2.0, bar.center().y - galley.size().y / 2.0);
        ui.painter().with_clip_rect(bar).galley(pos, galley, Color32::WHITE);
        vec![bar]
    }

    /// Channels matching the search box, in grid order.
    fn shown_channels(&self) -> Vec<usize> {
        let needle = self.search.trim().to_lowercase();
        (0..self.cfg.channels.len())
            .filter(|&i| needle.is_empty() || self.cfg.channels[i].name.to_lowercase().contains(&needle))
            .collect()
    }

    /// Channel tiles, 8 per row with three rows in view (more scroll with the
    /// mouse wheel), and an add tile at the end.
    fn channel_grid(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let shown = self.shown_channels();
        let tile_w = (rect.width() - GRID_GAP * (GRID_COLS as f32 - 1.0)) / GRID_COLS as f32;
        let mut action = None;
        let mut grid_ui = ui.new_child(UiBuilder::new().max_rect(rect).layout(Layout::top_down(Align::Min)));
        egui::ScrollArea::vertical()
            .max_height(rect.height())
            .auto_shrink([false, false])
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
            .show(&mut grid_ui, |ui| {
                ui.spacing_mut().item_spacing = Vec2::splat(GRID_GAP);
                let tiles = shown.len() + 1;
                for row in 0..tiles.div_ceil(GRID_COLS) {
                    ui.horizontal(|ui| {
                        for slot in row * GRID_COLS..((row + 1) * GRID_COLS).min(tiles) {
                            let a = match shown.get(slot) {
                                Some(&idx) => self.channel_tile(ui, idx, tile_w),
                                None => add_tile(ui, tile_w).then_some(ChannelAction::Add),
                            };
                            if a.is_some() {
                                action = a;
                            }
                        }
                    });
                }
            });
        self.scroll_to_cursor = false;
        match action {
            Some(ChannelAction::Play(i)) => self.play_channel(i),
            Some(ChannelAction::Edit(i)) => self.open_editor(Some(i)),
            Some(ChannelAction::Add) => self.open_editor(None),
            Some(ChannelAction::Remove(i)) => self.remove_channel(i),
            Some(ChannelAction::Swap(a, b)) => {
                self.cfg.channels.swap(a, b);
                let swap = |p: usize| match p {
                    p if p == a => b,
                    p if p == b => a,
                    p => p,
                };
                self.playing = self.playing.map(swap);
                self.cursor = self.cursor.map(swap);
                self.save_config();
            }
            None => {}
        }
    }

    /// One channel tile: number, name, playing marker; edit/delete on hover.
    fn channel_tile(&self, ui: &mut egui::Ui, idx: usize, width: f32) -> Option<ChannelAction> {
        let ch = &self.cfg.channels[idx];
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, TILE_HEIGHT), Sense::click());
        let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        let hovered = ui.rect_contains_pointer(rect);
        let playing = self.playing == Some(idx);
        if self.cursor == Some(idx) && self.scroll_to_cursor {
            resp.scroll_to_me(None);
        }
        let painter = ui.painter_at(rect);
        let fill = match (playing, hovered) {
            (true, _) => theme::SELECTED_BG,
            (false, true) => theme::RAISED,
            (false, false) => theme::CARD,
        };
        let line = if playing { theme::ACCENT } else { theme::LINE };
        painter.rect(rect, 12, fill, Stroke::new(1.0_f32, line), StrokeKind::Inside);
        let num_color = if playing { theme::ACCENT } else { theme::MUTED };
        painter.text(rect.min + Vec2::new(14.0, 12.0), Align2::LEFT_TOP, (idx + 1).to_string(), text::semibold(12.0), num_color);
        if playing && !hovered {
            let bars = Rect::from_center_size(pos2(rect.right() - 20.0, rect.top() + 20.0), Vec2::splat(14.0));
            icons::paint(&painter, bars, Icon::Bars, theme::ACCENT);
        }
        let name = theme::fit_text(&painter, &ch.name, text::semibold(13.0), theme::TEXT, width - 28.0, 2);
        painter.galley(pos2(rect.left() + 14.0, rect.bottom() - 12.0 - name.size().y), name, theme::TEXT);

        let mut action = None;
        if resp.clicked() {
            action = Some(ChannelAction::Play(idx));
        }
        resp.context_menu(|ui| {
            if ui.button("▶ Play").clicked() {
                action = Some(ChannelAction::Play(idx));
                ui.close_menu();
            }
            if ui.button("✏ Edit").clicked() {
                action = Some(ChannelAction::Edit(idx));
                ui.close_menu();
            }
            ui.separator();
            if ui.add_enabled(idx > 0, egui::Button::new("⬅ Move left")).clicked() {
                action = Some(ChannelAction::Swap(idx, idx - 1));
                ui.close_menu();
            }
            let last = idx + 1 >= self.cfg.channels.len();
            if ui.add_enabled(!last, egui::Button::new("➡ Move right")).clicked() {
                action = Some(ChannelAction::Swap(idx, idx + 1));
                ui.close_menu();
            }
            ui.separator();
            if ui.button("🗑 Delete").clicked() {
                action = Some(ChannelAction::Remove(idx));
                ui.close_menu();
            }
        });
        if hovered {
            // A child Ui, because `ui.put` would move the row's cursor and
            // make the following tiles slide over this one.
            let corner = Rect::from_min_max(rect.left_top() + Vec2::new(6.0, 6.0), rect.right_top() + Vec2::new(-6.0, 34.0));
            let mut buttons = ui.new_child(UiBuilder::new().max_rect(corner).layout(Layout::right_to_left(Align::Min)));
            buttons.spacing_mut().item_spacing.x = 2.0;
            let delete = theme::button(&mut buttons, Kind::Ghost, Some(Icon::Trash), "", None, 28.0, true);
            if delete.on_hover_text("Delete channel").clicked() {
                action = Some(ChannelAction::Remove(idx));
            }
            let edit = theme::button(&mut buttons, Kind::Ghost, Some(Icon::Pencil), "", None, 28.0, true);
            if edit.on_hover_text("Edit channel").clicked() {
                action = Some(ChannelAction::Edit(idx));
            }
        }
        action
    }

    /// Play the channel `step` tiles away (arrow keys) among the shown
    /// channels. Up/down past the grid's edge stay put, except down onto a
    /// shorter last row.
    fn move_cursor(&mut self, step: isize) {
        let shown = self.shown_channels();
        if shown.is_empty() {
            return;
        }
        let from = self.cursor.or(self.playing).and_then(|c| shown.iter().position(|&i| i == c));
        let last = shown.len() - 1;
        let to = match from {
            None => 0,
            Some(p) => {
                let target = p as isize + step;
                if target < 0 {
                    p
                } else if target as usize <= last {
                    target as usize
                } else if last / GRID_COLS > p / GRID_COLS {
                    last
                } else {
                    p
                }
            }
        };
        // Remembered even if it fails to play, so the next arrow moves on from it.
        self.cursor = Some(shown[to]);
        self.scroll_to_cursor = true;
        if self.playing != Some(shown[to]) {
            self.play_channel(shown[to]);
        }
    }

    fn remove_channel(&mut self, index: usize) {
        if index >= self.cfg.channels.len() {
            return;
        }
        match self.playing {
            Some(p) if p == index => self.stop(),
            Some(p) if p > index => self.playing = Some(p - 1),
            _ => {}
        }
        self.cursor = match self.cursor {
            Some(c) if c == index => None,
            Some(c) if c > index => Some(c - 1),
            c => c,
        };
        self.cfg.channels.remove(index);
        self.save_config();
    }

    fn settings_window(&mut self, ctx: &egui::Context) {
        let Some(draft) = &mut self.settings else { return };
        let (mut save, mut cancel) = (false, false);
        egui::Window::new("Settings")
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                egui::Grid::new("settings_grid")
                    .num_columns(2)
                    .spacing([12.0, 8.0])
                    .show(ui, |ui| {
                        ui.label("Server");
                        ui.add(
                            egui::TextEdit::singleline(&mut draft.server)
                                .hint_text("http://example.com:8080")
                                .desired_width(320.0),
                        );
                        ui.end_row();
                        ui.label("Username");
                        ui.add(
                            egui::TextEdit::singleline(&mut draft.username).desired_width(320.0),
                        );
                        ui.end_row();
                        ui.label("Password");
                        ui.add(
                            egui::TextEdit::singleline(&mut draft.password)
                                .password(true)
                                .desired_width(320.0),
                        );
                        ui.end_row();
                        ui.label("Stream format");
                        ui.horizontal(|ui| {
                            ui.radio_value(&mut draft.stream_format, "ts".to_string(), "TS");
                            ui.radio_value(&mut draft.stream_format, "m3u8".to_string(), "M3U8 (HLS)");
                        });
                        ui.end_row();
                        ui.label("Timeshift buffer");
                        ui.horizontal(|ui| {
                            ui.add(
                                egui::Slider::new(
                                    &mut draft.timeshift_minutes,
                                    0..=MAX_TIMESHIFT_MINUTES,
                                )
                                .step_by(5.0)
                                .suffix(" min"),
                            );
                            if draft.timeshift_minutes == 0 {
                                ui.weak("off");
                            }
                        });
                        ui.end_row();
                    });
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button("Save & Connect").clicked() {
                        save = true;
                    }
                    if ui.button("Cancel").clicked() {
                        cancel = true;
                    }
                });
            });
        if save {
            let d = self.settings.take().unwrap();
            self.cfg.server = d.server.trim().to_string();
            self.cfg.username = d.username.trim().to_string();
            self.cfg.password = d.password.trim().to_string();
            self.cfg.stream_format = d.stream_format;
            self.cfg.timeshift_minutes = d.timeshift_minutes;
            self.save_config();
            self.catalog = None;
            if self.cfg.has_credentials() {
                self.start_fetch(ctx);
            }
        } else if cancel {
            self.settings = None;
        }
    }

    fn editor_window(&mut self, ctx: &egui::Context) {
        let Some(ed) = &mut self.editor else { return };
        let catalog = self.catalog.as_ref();
        let (mut save, mut cancel, mut delete) = (false, false, false);
        let title = match ed.index {
            Some(i) => format!("Channel {}", i + 1),
            None => "New channel".to_string(),
        };

        egui::Window::new(title)
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .min_width(480.0)
            .show(ctx, |ui| {
                egui::Grid::new("editor_grid")
                    .num_columns(2)
                    .spacing([12.0, 8.0])
                    .show(ui, |ui| {
                        ui.label("Name");
                        ui.add(egui::TextEdit::singleline(&mut ed.name).desired_width(360.0));
                        ui.end_row();
                        ui.label("Source");
                        ui.horizontal(|ui| {
                            ui.radio_value(&mut ed.use_custom, false, "From my IPTV list");
                            ui.radio_value(&mut ed.use_custom, true, "Custom URL");
                        });
                        ui.end_row();
                        if ed.use_custom {
                            ui.label("Stream URL");
                            ui.add(
                                egui::TextEdit::singleline(&mut ed.custom_url)
                                    .hint_text("http://…/stream.m3u8")
                                    .desired_width(360.0),
                            );
                        } else {
                            ui.label("Stream ID");
                            ui.add(egui::TextEdit::singleline(&mut ed.stream_id).desired_width(120.0));
                        }
                        ui.end_row();
                    });

                if !ed.use_custom {
                    ui.add_space(6.0);
                    match catalog {
                        None => {
                            ui.weak("Connect in Settings to browse your channel list.");
                        }
                        Some(cat) => {
                            ui.horizontal(|ui| {
                                let current = cat
                                    .categories
                                    .iter()
                                    .find(|c| c.id == ed.category)
                                    .map_or("All categories".to_string(), |c| text::display(&c.name).into_owned());
                                egui::ComboBox::from_id_salt("category")
                                    .selected_text(current)
                                    .width(200.0)
                                    .height(400.0)
                                    .show_ui(ui, |ui| {
                                        ui.selectable_value(
                                            &mut ed.category,
                                            String::new(),
                                            "All categories",
                                        );
                                        for c in &cat.categories {
                                            ui.selectable_value(
                                                &mut ed.category,
                                                c.id.clone(),
                                                text::display(&c.name),
                                            );
                                        }
                                    });
                                ui.add(
                                    egui::TextEdit::singleline(&mut ed.search)
                                        .hint_text("🔍 Search channels")
                                        .desired_width(240.0),
                                );
                            });
                            let needle = ed.search.to_lowercase();
                            let filtered: Vec<_> = cat
                                .streams
                                .iter()
                                .filter(|s| ed.category.is_empty() || s.category_id == ed.category)
                                .filter(|s| needle.is_empty() || s.name_lc.contains(&needle))
                                .collect();
                            ui.weak(format!("{} channels — double-click to save", filtered.len()));
                            let row_h = ui.spacing().interact_size.y;
                            egui::ScrollArea::vertical()
                                .max_height(320.0)
                                .auto_shrink([false, false])
                                .show_rows(ui, row_h, filtered.len(), |ui, range| {
                                    for s in &filtered[range] {
                                        let r = ui.selectable_label(ed.stream_id == s.id, text::display(&s.name));
                                        if r.clicked() || r.double_clicked() {
                                            ed.stream_id = s.id.clone();
                                            ed.name = s.name.clone();
                                        }
                                        if r.double_clicked() {
                                            save = true;
                                        }
                                    }
                                });
                        }
                    }
                }

                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button("Save").clicked() {
                        save = true;
                    }
                    if ui.button("Cancel").clicked() {
                        cancel = true;
                    }
                    if ed.index.is_some() && ui.button("🗑 Delete channel").clicked() {
                        delete = true;
                    }
                });
            });

        if save {
            let ed = self.editor.as_ref().unwrap();
            let valid = if ed.use_custom {
                !ed.custom_url.trim().is_empty()
            } else {
                !ed.stream_id.trim().is_empty()
            };
            if !valid {
                self.status = "Pick a channel (or enter a URL) before saving.".into();
                return;
            }
            let ed = self.editor.take().unwrap();
            let index = ed.index.unwrap_or(self.cfg.channels.len());
            let name = if ed.name.trim().is_empty() {
                format!("Channel {}", index + 1)
            } else {
                ed.name.trim().to_string()
            };
            let ch = Channel {
                name,
                stream_id: if ed.use_custom { String::new() } else { ed.stream_id.trim().into() },
                custom_url: if ed.use_custom { ed.custom_url.trim().into() } else { String::new() },
            };
            match self.cfg.channels.get_mut(index) {
                Some(slot) => *slot = ch,
                None => self.cfg.channels.push(ch),
            }
            self.save_config();
            if self.playing == Some(index) {
                self.play_channel(index);
            }
        } else if delete {
            if let Some(index) = self.editor.take().unwrap().index {
                self.remove_channel(index);
            }
        } else if cancel {
            self.editor = None;
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        self.poll_fetch();
        if self.window_fit.is_none() {
            self.window_fit = window_fit::WindowFit::attach(frame);
        }
        if let Some(fit) = &mut self.window_fit {
            fit.update(ctx.input(|i| i.viewport().native_pixels_per_point), self.fullscreen);
        }
        if self.player.is_none() {
            match Player::attach(frame) {
                Ok(p) => self.player = Some(p),
                Err(e) => self.status = e,
            }
        }
        if let Some(exit) = self.player.as_mut().and_then(|p| p.poll()) {
            self.on_player_exit(exit);
        }
        self.poll_reconnect();
        if self.pip.is_some() && !self.is_playing() && self.reconnect_at.is_none() {
            self.exit_pip(ctx);
        }
        if let Some(pip) = &mut self.pip {
            if pip.place_pending {
                pip.place_pending = false;
                if let Some(fit) = &self.window_fit {
                    let ppp = ctx.input(|i| i.viewport().native_pixels_per_point).unwrap_or(1.0);
                    let size = PIP_SIZE * ppp;
                    let saved = self.cfg.pip_place.as_ref();
                    fit.place_on_screen(saved, size.x as i32, size.y as i32, PIP_MARGIN_PX);
                }
            }
        }

        let dialog_open = self.settings.is_some() || self.editor.is_some();
        if !dialog_open {
            let (f11, esc) = ctx.input(|i| (i.key_pressed(egui::Key::F11), i.key_pressed(egui::Key::Escape)));
            if self.pip.is_some() {
                if esc {
                    self.exit_pip(ctx);
                }
            } else if f11 {
                self.set_fullscreen(ctx, !self.fullscreen);
            } else if esc && self.fullscreen {
                self.set_fullscreen(ctx, false);
            }
            self.player_shortcuts(ctx);
        }

        // Hide the mouse cursor in fullscreen once it has been still for a second.
        if self.fullscreen && !dialog_open {
            let idle = ctx.input(|i| i.pointer.time_since_last_movement());
            if idle > 1.0 {
                ctx.set_cursor_icon(egui::CursorIcon::None);
            } else {
                ctx.request_repaint_after(Duration::from_secs_f32(1.05 - idle));
            }
        }

        let video_rect;
        let mut video_holes = Vec::new();
        let mut video_radius = 0.0;
        if self.pip.is_some() {
            (video_rect, video_holes) = self.pip_view(ctx);
        } else if self.fullscreen {
            video_rect = egui::CentralPanel::default()
                .frame(egui::Frame::default().fill(Color32::BLACK))
                .show(ctx, |ui| self.video_area(ui, ctx))
                .inner;
        } else {
            self.header(ctx);
            (video_rect, video_holes) = self.main_view(ctx);
            video_radius = (CARD_RADIUS - 1) as f32;
        }

        self.settings_window(ctx);
        self.editor_window(ctx);

        // Native video window can't be drawn under egui dialogs, so hide it while they're open.
        let dialog_open = self.settings.is_some() || self.editor.is_some();
        if let Some(p) = &mut self.player {
            if p.is_playing() && !dialog_open {
                p.set_bounds(video_rect, ctx.pixels_per_point());
                p.set_cutouts(video_rect, &video_holes, video_radius, ctx.pixels_per_point());
            } else {
                p.hide();
            }
        }

        ctx.request_repaint_after(Duration::from_millis(250));
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.remember_pip_place();
        // Stops mpv and deletes the timeshift buffer from disk.
        self.player = None;
        let _ = self.cfg.save();
    }
}

/// The tile after the last channel that opens the editor for a new one.
fn add_tile(ui: &mut egui::Ui, width: f32) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, TILE_HEIGHT), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let hovered = resp.hovered();
    let (fill, color) = if hovered { (theme::RAISED, theme::TEXT) } else { (Color32::TRANSPARENT, theme::MUTED) };
    ui.painter().rect(rect, 12, fill, Stroke::new(1.0_f32, theme::LINE_STRONG), StrokeKind::Inside);
    let galley = ui.painter().layout_no_wrap("Add channel".into(), text::semibold(13.0), color);
    let icon = Rect::from_center_size(rect.center() - Vec2::new(0.0, 10.0), Vec2::splat(16.0));
    icons::paint(ui.painter(), icon, Icon::Plus, color);
    ui.painter().galley(pos2(rect.center().x - galley.size().x / 2.0, rect.center().y + 4.0), galley, color);
    resp.clicked()
}

/// The timeshift row with nothing buffered yet (channel loading or stopped):
/// same layout as `timeshift_row`, nothing to click.
fn timeshift_placeholder(ui: &mut egui::Ui) {
    ui.spacing_mut().item_spacing.x = 14.0;
    ui.add_sized([56.0, 32.0], egui::Label::new(RichText::new("Live").size(13.0).color(theme::DISABLED)));
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        theme::button(ui, Kind::Outline, None, "GO LIVE", None, 32.0, false);
        let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width().max(40.0), 24.0), Sense::hover());
        let track = Rect::from_center_size(rect.center(), Vec2::new(rect.width() - 14.0, 4.0));
        ui.painter().rect_filled(track, 2, theme::LINE_STRONG);
    });
}

/// Grey text in the middle of the video area, shown when there is no video.
fn video_message(ui: &egui::Ui, rect: Rect, text: &str) {
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        text,
        FontId::proportional(20.0),
        theme::MUTED,
    );
}

/// Draws a tooltip under `anchor`, kept inside `bounds`, and returns its rect
/// (the PiP video must leave it free, or it would cover the tooltip).
fn pip_tooltip(ctx: &egui::Context, bounds: Rect, text: &str, anchor: Rect) -> Rect {
    let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("pip_tip")));
    let visuals = ctx.style().visuals.clone();
    let galley = painter.layout_no_wrap(text.to_string(), FontId::proportional(13.0), visuals.text_color());
    let size = galley.size() + Vec2::new(12.0, 8.0);
    let x = (anchor.center().x - size.x / 2.0).clamp(bounds.left() + 2.0, (bounds.right() - size.x - 2.0).max(bounds.left()));
    let tip = Rect::from_min_size(egui::pos2(x, anchor.bottom() + 6.0), size);
    painter.rect(
        tip,
        4.0,
        visuals.window_fill,
        visuals.window_stroke,
        egui::StrokeKind::Inside,
    );
    painter.galley(tip.min + Vec2::new(6.0, 4.0), galley, visuals.text_color());
    tip
}

/// "m:ss" or "h:mm:ss".
fn format_duration(secs: f64) -> String {
    let t = secs.max(0.0).round() as u64;
    let (h, m, s) = (t / 3600, t / 60 % 60, t % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

impl Drop for App {
    fn drop(&mut self) {
        let _ = self.cfg.save();
    }
}
