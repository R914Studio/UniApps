//! UniDown for Windows: paste a link, see the videos and images it holds, and
//! save them. The same features as the web version (../Web-App), as a native
//! Rust app that needs no server and no browser.

#![windows_subsystem = "windows"]

mod config;
mod download;
mod extract;
mod http;
mod model;
mod text;
mod theme;
mod thumbs;
mod tools;

use config::Config;
use download::Progress;
use eframe::egui::{self, pos2, vec2, Align, Align2, CornerRadius, Key, Layout, Rect, Sense, Stroke, StrokeKind, Vec2};
use model::{Kind, Post};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use theme::Look;
use tools::Tools;

const MAX_WIDTH: f32 = 1080.0;
const CARD_MIN: f32 = 200.0;
const GAP: f32 = 12.0;
const SHOW_DONE: Duration = Duration::from_millis(3500);

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("UniDown")
            .with_icon(eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png")).expect("valid app icon"))
            .with_inner_size([1060.0, 640.0])
            .with_min_inner_size([480.0, 520.0]),
        ..Default::default()
    };
    eframe::run_native("UniDown", options, Box::new(|cc| Ok(Box::new(App::new(cc)))))
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Filter {
    All,
    Videos,
    Images,
}

impl Filter {
    fn matches(self, kind: Kind) -> bool {
        match self {
            Filter::All => true,
            Filter::Videos => kind == Kind::Video,
            Filter::Images => kind == Kind::Image,
        }
    }
}

/// Which button a download belongs to.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Target {
    Item(usize),
    Bulk(Filter),
}

enum Button {
    Busy { label: String, progress: Option<f32> },
    Done { since: Instant, label: String },
    Failed { since: Instant },
}

enum ToolsState {
    Preparing(String),
    Ready,
    Failed(String),
}

enum Msg {
    Checked { generation: u64, result: Result<Post, String> },
    Progress { generation: u64, target: Target, label: String, progress: Option<f32> },
    Saved { generation: u64, target: Target, saved: Vec<PathBuf>, error: Option<String>, total: usize },
}

struct App {
    tools: Tools,
    tools_state: Arc<Mutex<ToolsState>>,
    config: Config,
    input: String,
    input_focused: bool,
    focus_input: bool,
    last_checked: String,
    status: String,
    status_error: bool,
    checking: bool,
    generation: u64,
    post: Option<Arc<Post>>,
    filter: Filter,
    qualities: Vec<usize>,
    previews: HashMap<usize, Option<egui::TextureHandle>>,
    buttons: HashMap<Target, Button>,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    thumbs: thumbs::Thumbs,
    logo: egui::TextureHandle,
}

impl App {
    fn new(cc: &eframe::CreationContext) -> Self {
        let ctx = cc.egui_ctx.clone();
        theme::apply(&ctx);
        let logo = {
            let png = eframe::icon_data::from_png_bytes(include_bytes!("../assets/logo.png")).expect("valid logo");
            let image = egui::ColorImage::from_rgba_unmultiplied([png.width as usize, png.height as usize], &png.rgba);
            ctx.load_texture("logo", image, egui::TextureOptions::LINEAR)
        };

        // Set up / update yt-dlp, gallery-dl and ffmpeg in the background.
        let tools = Tools::new();
        let tools_state = Arc::new(Mutex::new(ToolsState::Preparing("Getting ready…".into())));
        {
            let (tools, state, ctx) = (tools.clone(), tools_state.clone(), ctx.clone());
            std::thread::spawn(move || {
                let report = |msg: String| {
                    *state.lock().unwrap() = ToolsState::Preparing(msg);
                    ctx.request_repaint();
                };
                let result = tools.prepare(&report);
                *state.lock().unwrap() = match result {
                    Ok(()) => ToolsState::Ready,
                    Err(e) => ToolsState::Failed(e),
                };
                ctx.request_repaint();
            });
        }

        let (tx, rx) = channel();
        App {
            tools,
            tools_state,
            config: Config::load(),
            input: String::new(),
            input_focused: false,
            focus_input: true,
            last_checked: String::new(),
            status: String::new(),
            status_error: false,
            checking: false,
            generation: 0,
            post: None,
            filter: Filter::All,
            qualities: Vec::new(),
            previews: HashMap::new(),
            buttons: HashMap::new(),
            tx,
            rx,
            thumbs: thumbs::Thumbs::new(ctx),
            logo,
        }
    }

    fn set_status(&mut self, msg: impl Into<String>, error: bool) {
        self.status = msg.into();
        self.status_error = error;
    }

    // ------------------------------------------------------------- checking

    fn check(&mut self, ctx: &egui::Context) {
        let Some(url) = extract::valid_link(&self.input) else {
            if !self.input.trim().is_empty() {
                self.set_status("Please paste a valid HTTP or HTTPS link.", true);
            }
            return;
        };
        self.last_checked = self.input.trim().to_string();
        self.generation += 1;
        self.checking = true;
        self.post = None;
        self.buttons.clear();
        self.previews.clear();
        let name = extract::platform_name(extract::detect_platform(&url).unwrap_or("web")).to_string();
        self.set_status(format!("Checking {name} link…"), false);

        let (tools, state, tx, ctx, generation) =
            (self.tools.clone(), self.tools_state.clone(), self.tx.clone(), ctx.clone(), self.generation);
        std::thread::spawn(move || {
            // The first start downloads the tools; wait for them.
            while matches!(*state.lock().unwrap(), ToolsState::Preparing(_)) {
                std::thread::sleep(Duration::from_millis(200));
            }
            let result = extract::extract(&url, &tools);
            let _ = tx.send(Msg::Checked { generation, result });
            ctx.request_repaint();
        });
    }

    fn checked(&mut self, result: Result<Post, String>) {
        self.checking = false;
        match result {
            Ok(post) => {
                let (videos, images) = (post.count(Kind::Video), post.count(Kind::Image));
                let plural = |n: usize, word: &str| format!("{n} {word}{}", if n == 1 { "" } else { "s" });
                let found: Vec<String> =
                    [(videos, "video"), (images, "image")].iter().filter(|(n, _)| *n > 0).map(|(n, w)| plural(*n, w)).collect();
                self.set_status(format!("Found {}.", found.join(" and ")), false);
                self.qualities = vec![0; post.media.len()];
                self.filter = Filter::All;
                for (index, m) in post.media.iter().enumerate() {
                    if let Some(url) = &m.thumbnail {
                        self.thumbs.request(thumbs::Job {
                            generation: self.generation,
                            index,
                            url: url.clone(),
                            headers: m.thumb_headers.clone(),
                        });
                    }
                }
                self.post = Some(Arc::new(post));
            }
            Err(e) => self.set_status(e, true),
        }
    }

    // ------------------------------------------------------------- saving

    fn save(&mut self, ctx: &egui::Context, target: Target) {
        let Some(post) = self.post.clone() else { return };
        if matches!(self.buttons.get(&target), Some(Button::Busy { .. })) {
            return;
        }
        let jobs: Vec<(usize, usize)> = match target {
            Target::Item(i) => vec![(i, self.qualities[i])],
            Target::Bulk(f) => post.media.iter().enumerate().filter(|(_, m)| f.matches(m.kind)).map(|(i, _)| (i, 0)).collect(),
        };
        self.buttons.insert(target, Button::Busy { label: "Preparing…".into(), progress: None });
        let folder = self.config.folder();
        let (tools, tx, ctx, generation) = (self.tools.clone(), self.tx.clone(), ctx.clone(), self.generation);
        std::thread::spawn(move || {
            let total = jobs.len();
            let (mut saved, mut error) = (Vec::new(), None);
            for (n, (index, quality)) in jobs.into_iter().enumerate() {
                let prefix = if total > 1 { format!("{}/{total} · ", n + 1) } else { String::new() };
                let mut last = String::new();
                let mut report = |p: Progress| {
                    let (label, progress) = match p {
                        Progress::Fraction(f) => (format!("{prefix}Downloading {}%", (f * 100.0).round().min(100.0)), Some(f)),
                        Progress::Bytes(b) => (format!("{prefix}Downloading {}", bytes(b)), None),
                    };
                    if label != last {
                        last = label.clone();
                        let _ = tx.send(Msg::Progress { generation, target, label, progress });
                        ctx.request_repaint();
                    }
                };
                match download::save(&tools, &post, index, quality, &folder, &mut report) {
                    Ok(path) => saved.push(path),
                    Err(e) => error = Some(e),
                }
            }
            let _ = tx.send(Msg::Saved { generation, target, saved, error, total });
            ctx.request_repaint();
        });
    }

    fn saved(&mut self, target: Target, saved: Vec<PathBuf>, error: Option<String>, total: usize) {
        let folder = self.config.folder();
        if saved.is_empty() {
            self.buttons.insert(target, Button::Failed { since: Instant::now() });
            self.set_status(error.unwrap_or_else(|| "Download failed.".into()), true);
            return;
        }
        self.buttons.insert(target, Button::Done { since: Instant::now(), label: "Saved ✓".into() });
        let name = |p: &PathBuf| p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        match (saved.len(), error) {
            (1, None) => self.set_status(format!("Saved {} to {}.", name(&saved[0]), folder.display()), false),
            (n, None) => self.set_status(format!("Saved {n} files to {}.", folder.display()), false),
            (n, Some(e)) => self.set_status(format!("Saved {n} of {total} files. {e}"), true),
        }
    }

    fn poll(&mut self, ctx: &egui::Context) {
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                Msg::Checked { generation, result } if generation == self.generation => self.checked(result),
                Msg::Progress { generation, target, label, progress } if generation == self.generation => {
                    self.buttons.insert(target, Button::Busy { label, progress });
                }
                Msg::Saved { generation, target, saved, error, total } if generation == self.generation => {
                    self.saved(target, saved, error, total)
                }
                _ => {}
            }
        }
        while let Ok(loaded) = self.thumbs.done.try_recv() {
            if loaded.generation == self.generation {
                let tex = loaded.image.map(|img| {
                    ctx.load_texture(format!("preview-{}-{}", loaded.generation, loaded.index), img, egui::TextureOptions::LINEAR)
                });
                self.previews.insert(loaded.index, tex);
            }
        }
        // "Saved ✓" / "Failed, retry" go back to normal after a moment.
        self.buttons.retain(|_, b| match b {
            Button::Done { since, .. } | Button::Failed { since } => since.elapsed() < SHOW_DONE,
            Button::Busy { .. } => true,
        });
    }

    // ------------------------------------------------------------- drawing

    fn header(&mut self, ui: &mut egui::Ui, width: f32) {
        ui.add_space(6.0);
        let size = self.logo.size_vec2() * (64.0 / self.logo.size_vec2().y);
        let size = if size.x > width * 0.8 { size * (width * 0.8 / size.x) } else { size };
        ui.vertical_centered(|ui| ui.add(egui::Image::new((self.logo.id(), size))));
        ui.add_space(14.0);
    }

    fn search_bar(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let pasted = self.input_focused && ctx.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Paste(_))));
        let border = if self.input_focused { theme::GOLD } else { theme::BORDER };
        let mut submit = false;
        egui::Frame::new()
            .fill(theme::SURFACE)
            .stroke(Stroke::new(1.0_f32, border))
            .corner_radius(10)
            .inner_margin(8)
            .show(ui, |ui| {
                ui.allocate_ui_with_layout(vec2(ui.available_width(), 48.0), Layout::right_to_left(Align::Center), |ui| {
                    let label = if self.checking { "Checking…" } else { "Check link" };
                    let progress = self.checking.then_some(None);
                    if theme::action_button(ui, vec2(150.0, 48.0), label, Look::Primary, progress, !self.checking).clicked() {
                        submit = true;
                    }
                    if self.input.is_empty() {
                        if theme::ghost_button(ui, "Paste").on_hover_text("Paste a link from the clipboard").clicked() {
                            match arboard::Clipboard::new().and_then(|mut c| c.get_text()) {
                                Ok(text) if !text.trim().is_empty() => {
                                    self.input = extract::normalize_url(&text);
                                    submit = true;
                                }
                                _ => self.set_status("The clipboard has no link. Copy one, then press Paste or Ctrl+V.", false),
                            }
                        }
                    } else if theme::ghost_button(ui, "✕").on_hover_text("Clear").clicked() {
                        self.input.clear();
                        self.set_status("", false);
                        self.focus_input = true;
                    }
                    // The field itself: a canvas-dark box with a gold.deep
                    // outline that turns gold while typing (UniView focus style).
                    let line = if self.input_focused { theme::GOLD } else { theme::GOLD_DEEP };
                    let resp = egui::Frame::new()
                        .fill(theme::CANVAS)
                        .stroke(Stroke::new(1.0_f32, line))
                        .corner_radius(6)
                        .show(ui, |ui| {
                            let edit = egui::TextEdit::singleline(&mut self.input)
                                .hint_text(egui::RichText::new("Paste any webpage, image, video or social link…").color(theme::MUTED))
                                .font(text::regular(16.0))
                                .text_color(theme::TEXT)
                                .frame(false)
                                .margin(vec2(10.0, 13.0))
                                .desired_width(ui.available_width());
                            ui.add(edit)
                        })
                        .inner;
                    if self.focus_input {
                        resp.request_focus();
                        self.focus_input = false;
                    }
                    self.input_focused = resp.has_focus();
                    if resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                        submit = true;
                    }
                });
            });
        // Check a link as soon as it's pasted, like the web version.
        if pasted && extract::valid_link(&self.input).is_some() && self.input.trim() != self.last_checked {
            submit = true;
        }
        if submit && !self.checking {
            self.check(ctx);
        }
    }

    fn status_line(&mut self, ui: &mut egui::Ui) {
        ui.add_space(6.0);
        let setup = match &*self.tools_state.lock().unwrap() {
            ToolsState::Preparing(msg) => Some((format!("First start, setting up the download tools: {msg}"), false)),
            ToolsState::Failed(e) => Some((format!("Couldn't set up the download tools: {e}"), true)),
            ToolsState::Ready => None,
        };
        ui.vertical_centered(|ui| {
            if !self.status.is_empty() {
                let color = if self.status_error { theme::GOLD_BRIGHT } else { theme::MUTED };
                ui.label(egui::RichText::new(&self.status).color(color).size(14.0));
            }
            if let Some((msg, error)) = setup {
                if error || self.tools_prepared_once() {
                    let color = if error { theme::GOLD_BRIGHT } else { theme::MUTED };
                    ui.label(egui::RichText::new(msg).color(color).size(13.0));
                }
            }
        });
        ui.add_space(8.0);
    }

    /// Only mention the tool setup when it's actually downloading something.
    fn tools_prepared_once(&self) -> bool {
        !(self.tools.ytdlp().exists() && self.tools.gallerydl().exists() && self.tools.has_ffmpeg())
    }

    fn results(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, width: f32) {
        let Some(post) = self.post.clone() else { return };
        let (videos, images) = (post.count(Kind::Video), post.count(Kind::Image));
        let both = videos > 0 && images > 0;

        // Platform, title, author
        {
            let (rect, _) = ui.allocate_exact_size(vec2(width, 26.0), Sense::hover());
            let name = format!("    {}", extract::platform_name(&post.platform).to_uppercase());
            let pill = theme::pill(ui.painter(), rect.min, &name, theme::RAISED, theme::TEXT, false);
            ui.painter().circle_filled(pos2(pill.left() + 13.0, pill.center().y), 4.0, theme::GOLD);
        }
        ui.add(egui::Label::new(egui::RichText::new(text::display(&post.title)).font(text::semibold(18.0)).color(theme::TEXT)).wrap());
        if let Some(author) = &post.author {
            ui.label(egui::RichText::new(format!("by {}", text::display(author))).color(theme::MUTED));
        }

        // Download-all buttons
        let mut bulk: Vec<(Filter, String)> = Vec::new();
        if post.media.len() > 1 {
            if both {
                if videos > 1 {
                    bulk.push((Filter::Videos, format!("All videos ({videos})")));
                }
                if images > 1 {
                    bulk.push((Filter::Images, format!("All images ({images})")));
                }
                bulk.push((Filter::All, "Everything".into()));
            } else {
                bulk.push((Filter::All, format!("Download all {}", post.media.len())));
            }
        }
        if !bulk.is_empty() {
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                for (filter, idle) in bulk {
                    let target = Target::Bulk(filter);
                    if self.button(ui, target, &idle, Look::Plain, vec2(200.0, 44.0)).clicked() {
                        self.save(ctx, target);
                    }
                }
            });
        }

        // Tabs, only when the post has both kinds
        if both {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                for (f, label) in [
                    (Filter::All, format!("All ({})", post.media.len())),
                    (Filter::Videos, format!("Videos ({videos})")),
                    (Filter::Images, format!("Images ({images})")),
                ] {
                    if theme::tab(ui, &label, self.filter == f).clicked() {
                        self.filter = f;
                    }
                }
            });
        }
        ui.add_space(8.0);

        // Cards
        let cols = (((width + GAP) / (CARD_MIN + GAP)).floor() as usize).max(1);
        let card_w = ((width - GAP * (cols - 1) as f32) / cols as f32).floor();
        let shown: Vec<usize> = (0..post.media.len()).filter(|&i| self.filter.matches(post.media[i].kind)).collect();
        for row in shown.chunks(cols) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = GAP;
                for &index in row {
                    self.card(ui, ctx, &post, index, card_w);
                }
            });
            ui.add_space(GAP - ui.spacing().item_spacing.y);
        }
        ui.add_space(12.0);
    }

    /// A download button that shows its download's state.
    fn button(&mut self, ui: &mut egui::Ui, target: Target, idle: &str, idle_look: Look, size: Vec2) -> egui::Response {
        match self.buttons.get(&target) {
            Some(Button::Busy { label, progress }) => theme::action_button(ui, size, label, idle_look, Some(*progress), false),
            Some(Button::Done { label, .. }) => theme::action_button(ui, size, label, Look::Done, None, true),
            Some(Button::Failed { .. }) => theme::action_button(ui, size, "Failed, retry", Look::Failed, None, true),
            None => theme::action_button(ui, size, idle, idle_look, None, true),
        }
    }

    fn card(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, post: &Post, index: usize, w: f32) {
        let media = &post.media[index];
        let body_h = 10.0 + 32.0 + 8.0 + 42.0 + 10.0;
        let (rect, _) = ui.allocate_exact_size(vec2(w, w + body_h), Sense::hover());
        let hovered = ui.rect_contains_pointer(rect);
        let p = ui.painter().clone();
        p.rect(rect, 10, theme::SURFACE, Stroke::new(1.0_f32, if hovered { theme::GOLD } else { theme::BORDER }), StrokeKind::Inside);

        // Preview
        let thumb = Rect::from_min_size(rect.min, vec2(w, w)).shrink(1.0);
        let top = CornerRadius { nw: 9, ne: 9, sw: 0, se: 0 };
        p.rect_filled(thumb, top, theme::CANVAS);
        match self.previews.get(&index) {
            Some(Some(tex)) => theme::image_cover(&p, thumb, tex, top),
            Some(None) | None if media.thumbnail.is_none() || self.previews.contains_key(&index) => {
                let mark = if media.kind == Kind::Video { "▶" } else { "No preview" };
                let size = if media.kind == Kind::Video { 42.0 } else { 14.0 };
                p.text(thumb.center(), Align2::CENTER_CENTER, mark, text::regular(size), theme::MUTED.gamma_multiply(0.6));
            }
            _ => {}
        }
        let (kind_label, kind_color) =
            if media.kind == Kind::Video { ("▶ VIDEO", theme::GOLD_BRIGHT) } else { ("IMAGE", theme::TEXT) };
        let veil = theme::SURFACE.gamma_multiply(0.85);
        theme::pill(&p, thumb.min + vec2(10.0, 10.0), kind_label, veil, kind_color, false);
        if let Some(d) = media.duration.filter(|d| *d > 0.0) {
            let s = d.round() as u64;
            theme::pill(&p, pos2(thumb.right() - 10.0, thumb.bottom() - 34.0), &format!("{}:{:02}", s / 60, s % 60), veil, theme::TEXT, true);
        }

        // Size, quality and the download button
        let body = Rect::from_min_max(pos2(rect.left() + 10.0, thumb.bottom() + 10.0), pos2(rect.right() - 10.0, rect.bottom() - 10.0));
        ui.scope_builder(egui::UiBuilder::new().max_rect(body).layout(Layout::top_down(Align::Min)), |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            ui.allocate_ui_with_layout(vec2(body.width(), 32.0), Layout::left_to_right(Align::Center), |ui| {
                let dims = match (media.width, media.height) {
                    (Some(w), Some(h)) => format!("{w}×{h}"),
                    _ => if media.kind == Kind::Video { "Video".into() } else { "Image".into() },
                };
                ui.label(egui::RichText::new(dims).color(theme::MUTED).size(13.0));
                if media.qualities.len() > 1 {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let selected = &mut self.qualities[index];
                        let before = *selected;
                        egui::ComboBox::from_id_salt(("quality", self.generation, index))
                            .selected_text(&media.qualities[*selected].label)
                            .width((body.width() * 0.55).min(150.0))
                            .show_ui(ui, |ui| {
                                for (qi, q) in media.qualities.iter().enumerate() {
                                    ui.selectable_value(selected, qi, &q.label);
                                }
                            });
                        if *selected != before {
                            self.buttons.remove(&Target::Item(index));
                        }
                    });
                }
            });
            let idle = if media.kind == Kind::Video { "Download video" } else { "Download image" };
            if self.button(ui, Target::Item(index), idle, Look::Primary, vec2(body.width(), 42.0)).clicked() {
                self.save(ctx, Target::Item(index));
            }
        });
    }

    fn footer(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("footer")
            .frame(egui::Frame::new().fill(theme::SURFACE).inner_margin(egui::Margin::symmetric(16, 8)).stroke(Stroke::new(1.0_f32, theme::BORDER)))
            .show(ctx, |ui| {
                // One fixed-height row, everything centred on it: the folder
                // on the left, Change… and Open folder together on the right.
                let folder = self.config.folder();
                ui.allocate_ui_with_layout(vec2(ui.available_width(), 36.0), Layout::right_to_left(Align::Center), |ui| {
                    if theme::ghost_button(ui, "Open folder").clicked() {
                        let _ = std::fs::create_dir_all(&folder);
                        let _ = std::process::Command::new("explorer").arg(&folder).spawn();
                    }
                    if theme::ghost_button(ui, "Change…").on_hover_text("Choose where downloads are saved").clicked() {
                        if let Some(dir) = rfd::FileDialog::new().set_directory(&folder).pick_folder() {
                            self.config.folder = Some(dir);
                            self.config.save();
                        }
                    }
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        ui.label(egui::RichText::new("Saving to").font(text::regular(14.0)).color(theme::MUTED));
                        ui.add(
                            egui::Label::new(egui::RichText::new(folder.display().to_string()).font(text::regular(14.0)).color(theme::TEXT))
                                .truncate(),
                        );
                    });
                });
            });
    }
}

fn bytes(n: u64) -> String {
    let units = ["B", "KB", "MB", "GB"];
    let (mut v, mut i) = (n as f64, 0);
    while v >= 1024.0 && i < units.len() - 1 {
        v /= 1024.0;
        i += 1;
    }
    if i == 0 {
        format!("{v:.0} {}", units[i])
    } else {
        format!("{v:.1} {}", units[i])
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll(ctx);
        if !self.buttons.is_empty() {
            ctx.request_repaint_after(Duration::from_millis(250));
        }
        self.footer(ctx);
        // Logo, search bar and status stay put; only the results scroll.
        egui::TopBottomPanel::top("search")
            .frame(egui::Frame::new().fill(theme::CANVAS).inner_margin(egui::Margin { left: 20, right: 20, top: 18, bottom: 0 }))
            .show_separator_line(false)
            .show(ctx, |ui| {
                centered(ui, |ui, width| {
                    self.header(ui, width);
                    self.search_bar(ui, ctx);
                    self.status_line(ui);
                });
            });
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(theme::CANVAS).inner_margin(egui::Margin { left: 20, right: 20, top: 0, bottom: 12 }))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().auto_shrink([false; 2]).show(ui, |ui| {
                    centered(ui, |ui, width| self.results(ui, ctx, width));
                });
            });
    }
}

/// Runs `add` in a column at most MAX_WIDTH wide, centred in `ui`.
fn centered(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui, f32)) {
    let full = ui.available_width();
    let width = full.min(MAX_WIDTH);
    let pad = ((full - width) / 2.0).max(0.0);
    ui.horizontal_top(|ui| {
        ui.add_space(pad);
        ui.vertical(|ui| {
            ui.set_width(width);
            add(ui, width);
        });
    });
}
