//! The screens before a safe is open. UniSafe has one safe, set up once by
//! the installer (`unisafe --setup`: create it, or use an existing safe file
//! after reinstalling). A normal start goes straight to the password.

use crate::crypto::KdfCost;
use crate::explorer::Explorer;
use crate::icons::{self, Icon};
use crate::safe::{self, Opened};
use crate::settings::Settings;
use crate::theme::{self, Look};
use crate::{text, vault, GB};
use eframe::egui::{self, pos2, vec2, Align, Align2, Color32, Layout, Rect, RichText, Stroke, Vec2};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex};

/// The file name UniSafe gives a new safe inside the chosen folder.
pub const SAFE_NAME: &str = "UniSafe.safe";

enum Screen {
    /// Setup (from the installer): create the safe or use an existing one.
    Welcome,
    /// Setup finished.
    Done,
    /// A normal start without a safe set up.
    NotSetUp,
    Create(Box<CreateForm>),
    Creating(Arc<Mutex<(f32, Option<Result<(), String>>)>>),
    Unlock(Unlock),
    Open(Box<Explorer>),
}

#[derive(Default)]
struct CreateForm {
    folder: Option<PathBuf>,
    size1: String,
    size2: String,
    /// Safe 1, its repeat, safe 2, its repeat, wipe, its repeat.
    pw: [String; 6],
    show: bool,
    understood: bool,
    error: String,
}

#[derive(Default)]
struct Unlock {
    password: String,
    busy: Option<Receiver<Result<Opened, String>>>,
    wiping: Arc<AtomicBool>,
    message: String,
    focus: bool,
    /// When the last wrong password was entered (for the shake).
    shaken: Option<std::time::Instant>,
}

pub struct App {
    /// Started by the installer to set up the safe.
    setup: bool,
    settings: Settings,
    screen: Screen,
    logo: egui::TextureHandle,
    /// The padlock icon, for the password screen's dial.
    icon: egui::TextureHandle,
}

impl App {
    pub fn new(cc: &eframe::CreationContext, setup: bool) -> Self {
        let ctx = &cc.egui_ctx;
        theme::apply(ctx);
        let png = eframe::icon_data::from_png_bytes(include_bytes!("../assets/logo.png")).expect("valid logo");
        let image = egui::ColorImage::from_rgba_unmultiplied([png.width as usize, png.height as usize], &png.rgba);
        let logo = ctx.load_texture("logo", image, egui::TextureOptions::LINEAR);
        let png = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png")).expect("valid icon");
        let image = egui::ColorImage::from_rgba_unmultiplied([png.width as usize, png.height as usize], &png.rgba);
        let icon = ctx.load_texture("icon", image, egui::TextureOptions::LINEAR);
        let settings = Settings::load();
        let screen = if setup {
            Screen::Welcome
        } else if settings.safe_path.is_some() {
            Screen::Unlock(Unlock { focus: true, ..Default::default() })
        } else {
            Screen::NotSetUp
        };
        App { setup, settings, screen, logo, icon }
    }

    fn logo(&self, ui: &mut egui::Ui, height: f32) {
        draw_logo(ui, &self.logo, height);
    }

    fn welcome(&mut self, ui: &mut egui::Ui) {
        centered_column(ui, 520.0, |ui| {
            ui.add_space(60.0);
            self.logo(ui, 64.0);
            ui.add_space(18.0);
            ui.vertical_centered(|ui| {
                ui.label(RichText::new("Set up your safe").font(text::semibold(18.0)).color(theme::TEXT));
                ui.label(RichText::new("UniSafe keeps one safe with two sections, each with its own password.").color(theme::MUTED).size(14.0));
            });
            ui.add_space(30.0);
            if theme::action_button(ui, vec2(520.0, 52.0), "Create the safe", Look::Primary, None, true).clicked() {
                self.screen = Screen::Create(Box::new(CreateForm { size1: "10".into(), size2: "5".into(), ..Default::default() }));
            }
            ui.add_space(10.0);
            if theme::action_button(ui, vec2(520.0, 52.0), "Use an existing safe file", Look::Plain, None, true)
                .on_hover_text("If you're reinstalling UniSafe and kept your safe")
                .clicked()
            {
                self.pick_existing();
            }
        });
    }

    fn message(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, title: &str, detail: &str, close: bool) {
        let logo = self.logo.clone();
        let small = ui.available_width() < 420.0;
        centered_column(ui, if small { 280.0 } else { 460.0 }, |ui| {
            ui.add_space(if small { 70.0 } else { 110.0 });
            draw_logo(ui, &logo, if small { 44.0 } else { 64.0 });
            ui.add_space(if small { 18.0 } else { 26.0 });
            heading(ui, title);
            ui.add_space(6.0);
            ui.vertical_centered(|ui| ui.label(RichText::new(detail).color(theme::MUTED).size(14.0)));
            ui.add_space(24.0);
            if close && theme::action_button(ui, vec2(ui.available_width(), 44.0), "Close", Look::Primary, None, true).clicked() {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        });
    }

    fn pick_existing(&mut self) {
        let title = if self.setup { "Choose your safe file" } else { "Find your safe file" };
        if let Some(path) = rfd::FileDialog::new().set_title(title).add_filter("UniSafe safe", &["safe"]).add_filter("All files", &["*"]).pick_file() {
            self.settings.safe_path = Some(path);
            self.settings.save();
            self.screen = if self.setup { Screen::Done } else { Screen::Unlock(Unlock { focus: true, ..Default::default() }) };
        }
    }

    fn create_form(&mut self, ui: &mut egui::Ui) {
        let Screen::Create(form) = &mut self.screen else { return };
        let mut start: Option<(PathBuf, [u64; 2], [String; 3])> = None;
        let mut back = false;
        egui::ScrollArea::vertical().show(ui, |ui| {
            centered_column(ui, 560.0, |ui| {
                ui.add_space(24.0);
                heading(ui, "Create a new safe");
                ui.add_space(14.0);

                // 1. Where
                step(ui, "1", "Where should the safe be kept?");
                ui.horizontal(|ui| {
                    let label = form.folder.as_ref().map_or("No folder chosen".to_string(), |f| f.join(SAFE_NAME).display().to_string());
                    let color = if form.folder.is_some() { theme::TEXT } else { theme::MUTED };
                    ui.add(egui::Label::new(RichText::new(label).color(color)).truncate());
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if theme::action_button(ui, vec2(140.0, 36.0), "Choose folder…", Look::Plain, None, true).clicked() {
                            if let Some(f) = rfd::FileDialog::new().set_title("Where should the safe be kept?").pick_folder() {
                                form.folder = Some(f);
                            }
                        }
                    });
                });
                ui.add_space(14.0);

                // 2. Sizes
                step(ui, "2", "How big should each section be?");
                ui.horizontal(|ui| {
                    size_field(ui, "Section 1", &mut form.size1);
                    ui.add_space(20.0);
                    size_field(ui, "Section 2", &mut form.size2);
                });
                let sizes = [parse_gb(&form.size1), parse_gb(&form.size2)];
                let free = form.folder.as_deref().and_then(disk_free);
                if let (Some(a), Some(b)) = (sizes[0], sizes[1]) {
                    let total = safe::file_size([a, b]);
                    let mut msg = format!("The safe file will be {:.1} GB.", total as f64 / GB as f64);
                    if let Some(free) = free {
                        msg.push_str(&format!(" {:.1} GB free on that drive.", free as f64 / GB as f64));
                    }
                    ui.label(RichText::new(msg).color(theme::MUTED).size(13.0));
                }
                ui.label(RichText::new("Each section can be made bigger later, but never smaller.").color(theme::MUTED).size(13.0));
                ui.add_space(14.0);

                // 3. Passwords
                step(ui, "3", "Choose the three passwords");
                ui.label(
                    RichText::new("Each password opens its own section. The third one wipes both sections when it is used.")
                        .color(theme::MUTED)
                        .size(13.0),
                );
                ui.add_space(6.0);
                let show = form.show;
                for (i, label) in ["Section 1 password", "Section 2 password", "Wipe password"].iter().enumerate() {
                    ui.label(RichText::new(*label).color(theme::TEXT).size(14.0));
                    ui.horizontal(|ui| {
                        password_field(ui, &mut form.pw[i * 2], "Password", show, 270.0);
                        password_field(ui, &mut form.pw[i * 2 + 1], "Type it again", show, 270.0);
                    });
                    ui.add_space(4.0);
                }
                ui.checkbox(&mut form.show, "Show passwords");
                ui.add_space(14.0);

                // 4. No recovery
                step(ui, "4", "There is no way to recover a password");
                ui.label(
                    RichText::new(
                        "UniSafe can't open a safe without its password, and nobody else can either. \
                         If you forget a password, the files in that safe are lost for good.",
                    )
                    .color(theme::MUTED)
                    .size(13.0),
                );
                ui.checkbox(&mut form.understood, "I understand that a forgotten password can't be recovered");
                ui.add_space(16.0);

                if !form.error.is_empty() {
                    ui.label(RichText::new(&form.error).color(theme::GOLD_BRIGHT));
                    ui.add_space(8.0);
                }
                ui.horizontal(|ui| {
                    if theme::action_button(ui, vec2(120.0, 44.0), "Back", Look::Plain, None, true).clicked() {
                        back = true;
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if theme::action_button(ui, vec2(200.0, 44.0), "Create the safe", Look::Primary, None, true).clicked() {
                            match validate(form, sizes, free) {
                                Ok(go) => start = Some(go),
                                Err(e) => form.error = e,
                            }
                        }
                    });
                });
                ui.add_space(30.0);
            });
        });
        if back {
            self.screen = Screen::Welcome;
        }
        if let Some((path, sizes, pw)) = start {
            let state = Arc::new(Mutex::new((0.0f32, None)));
            let st = state.clone();
            let ctx = ui.ctx().clone();
            self.settings.safe_path = Some(path.clone());
            std::thread::spawn(move || {
                let result = safe::create(&path, sizes, [&pw[0], &pw[1], &pw[2]], KdfCost::STRONG, &mut |p| {
                    st.lock().unwrap().0 = p;
                    ctx.request_repaint();
                })
                .map_err(|e| e.to_string());
                if result.is_err() {
                    let _ = std::fs::remove_file(&path);
                }
                st.lock().unwrap().1 = Some(result);
                ctx.request_repaint();
            });
            self.screen = Screen::Creating(state);
        }
    }

    fn creating(&mut self, ui: &mut egui::Ui) {
        let Screen::Creating(state) = &self.screen else { return };
        let (fraction, result) = {
            let s = state.lock().unwrap();
            (s.0, s.1.clone())
        };
        match result {
            Some(Ok(())) => {
                self.settings.wrong_tries = 0;
                self.settings.save();
                self.screen = Screen::Done;
            }
            Some(Err(e)) => {
                self.settings.safe_path = None;
                self.settings.save();
                let mut form = CreateForm { size1: "10".into(), size2: "5".into(), ..Default::default() };
                form.error = format!("The safe couldn't be created: {e}");
                self.screen = Screen::Create(Box::new(form));
            }
            None => centered_column(ui, 460.0, |ui| {
                ui.add_space(140.0);
                heading(ui, "Creating your safe…");
                ui.add_space(14.0);
                ui.add(egui::ProgressBar::new(fraction).desired_height(10.0).fill(theme::GOLD));
                ui.add_space(8.0);
                ui.vertical_centered(|ui| {
                    ui.label(
                        RichText::new(format!("{:.0}% · filling the safe with random data so nothing shows what's in it", fraction * 100.0))
                            .color(theme::MUTED)
                            .size(13.0),
                    );
                });
            }),
        }
    }

    fn unlock(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let Some(path) = self.settings.safe_path.clone() else {
            self.screen = Screen::Welcome;
            return;
        };
        let Screen::Unlock(state) = &mut self.screen else { return };

        // A password being tried?
        let mut opened = None;
        if let Some(rx) = &state.busy {
            if let Ok(result) = rx.try_recv() {
                state.busy = None;
                state.password.clear();
                state.focus = true;
                match result {
                    Ok(Opened::Safe(fs)) => opened = Some(fs),
                    Ok(Opened::Wrong) => {
                        self.settings.note_wrong();
                        state.message = "Wrong password.".into();
                        state.shaken = Some(std::time::Instant::now());
                    }
                    Err(e) => state.message = format!("The safe couldn't be opened: {e}"),
                }
            }
        }
        if let Some(fs) = opened {
            self.settings.note_right();
            normal_window(ctx);
            self.screen = Screen::Open(Box::new(Explorer::new(fs, path, ctx, self.logo.clone())));
            return;
        }

        let wait = self.settings.wait_left();
        let icon = self.icon.clone();
        let busy = state.busy.is_some();
        let wiping = state.wiping.load(Ordering::Relaxed);
        let missing = !path.exists();
        let mut submit = false;
        let mut choose_other = false;

        // The glass panel, the dial and the wordmark.
        let panel = vault::glass(ui, ctx, !busy);
        let t = ui.input(|i| i.time) as f32;
        let cx = panel.center().x;
        let dial = pos2(cx, panel.top() + 118.0);
        let speed = if busy { if wiping { 2.0 } else { 7.0 } } else { 1.0 };
        vault::dial(ui.painter(), dial, t, speed, 0.78);
        if busy && wiping {
            let a = (t * 1.6).sin() * 0.4 + 0.6;
            icons::paint(ui.painter(), Rect::from_center_size(dial, Vec2::splat(44.0)), Icon::Hourglass, theme::GOLD.gamma_multiply(a));
        } else {
            let r = Rect::from_center_size(dial, Vec2::splat(76.0));
            ui.painter().image(icon.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        }
        vault::wordmark(ui.painter(), pos2(cx, panel.top() + 232.0), 26.0);
        let below = panel.top() + 266.0;
        let width = panel.width() - 72.0;
        let column = Rect::from_min_size(pos2(cx - width / 2.0, below), vec2(width, panel.bottom() - below - 18.0));
        let mut col = ui.new_child(egui::UiBuilder::new().max_rect(column).layout(Layout::top_down(Align::Center)));

        if busy {
            let label = if wiping { "WORKING…" } else { "UNLOCKING…" };
            vault::caption(col.painter(), pos2(cx, below + 40.0), label, theme::GOLD_BRIGHT);
        } else if missing {
            vault::caption(col.painter(), pos2(cx, below + 6.0), "SAFE NOT FOUND", theme::GOLD_BRIGHT);
            col.add_space(22.0);
            col.label(RichText::new("If the safe is on a USB stick or another drive, connect it.").color(theme::MUTED).size(12.5));
            col.add_space(10.0);
            if theme::action_button(&mut col, vec2(width, 38.0), "Try again", Look::Primary, None, true).clicked() {
                state.message.clear();
            }
            col.add_space(6.0);
            if theme::action_button(&mut col, vec2(width, 38.0), "Find the safe file", Look::Plain, None, true)
                .on_hover_text(path.display().to_string())
                .clicked()
            {
                choose_other = true;
            }
        } else {
            vault::caption(col.painter(), pos2(cx, below + 6.0), "ENTER PASSWORD", theme::MUTED);
            col.add_space(22.0);
            // The password field, with a glowing frame (and a shake after a wrong one).
            let shake = vault::shake(state.shaken);
            let (slot, _) = col.allocate_exact_size(vec2(width, 42.0), egui::Sense::hover());
            let field = slot.translate(vec2(shake, 0.0));
            let focused = col.memory(|m| m.has_focus(egui::Id::new("unlock-password")));
            vault::field_frame(col.painter(), field, focused);
            let mut inner = col.new_child(egui::UiBuilder::new().max_rect(field.shrink2(vec2(10.0, 0.0))).layout(Layout::left_to_right(Align::Center)));
            let resp = inner.add(
                egui::TextEdit::singleline(&mut state.password)
                    .id(egui::Id::new("unlock-password"))
                    .password(true)
                    .frame(false)
                    .horizontal_align(Align::Center)
                    .font(text::regular(17.0))
                    .text_color(theme::GOLD_BRIGHT)
                    .desired_width(field.width() - 20.0),
            );
            if state.focus {
                resp.request_focus();
                state.focus = false;
            }
            if resp.lost_focus() && col.input(|i| i.key_pressed(egui::Key::Enter)) {
                submit = true;
            }
            col.add_space(12.0);
            let can = wait.is_zero() && !state.password.is_empty();
            if theme::action_button(&mut col, vec2(width, 40.0), "UNLOCK", Look::Primary, None, can).clicked() {
                submit = true;
            }
            col.add_space(10.0);
            if !wait.is_zero() {
                col.label(RichText::new(format!("Too many wrong passwords. Try again in {}.", nice_wait(wait.as_secs()))).color(theme::GOLD_BRIGHT).size(12.5));
                ctx.request_repaint_after(std::time::Duration::from_millis(500));
            } else if !state.message.is_empty() {
                col.label(RichText::new(&state.message).color(theme::GOLD_BRIGHT).size(12.5));
            }
            if col.input(|i| i.key_pressed(egui::Key::Escape)) {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
        if choose_other {
            self.pick_existing();
            return;
        }
        if submit && wait.is_zero() && !state.password.is_empty() {
            let (tx, rx) = channel();
            let password = std::mem::take(&mut state.password);
            let wiping = Arc::new(AtomicBool::new(false));
            state.wiping = wiping.clone();
            state.busy = Some(rx);
            state.message.clear();
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                let result = safe::open(&path, &password, KdfCost::STRONG, &mut |_| {
                    if !wiping.swap(true, Ordering::Relaxed) {
                        ctx.request_repaint();
                    }
                });
                let _ = tx.send(result.map_err(|e| e.to_string()));
                ctx.request_repaint();
            });
        }
    }
}

/// The safe window after the password screen: title bar back, resizable,
/// a normal size, centred on the screen.
fn normal_window(ctx: &egui::Context) {
    let size = vec2(960.0, 600.0);
    ctx.send_viewport_cmd(egui::ViewportCommand::Decorations(true));
    ctx.send_viewport_cmd(egui::ViewportCommand::Resizable(true));
    ctx.send_viewport_cmd(egui::ViewportCommand::MinInnerSize(vec2(640.0, 480.0)));
    ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
    if let Some(monitor) = ctx.input(|i| i.viewport().monitor_size) {
        let at = ((monitor - size) / 2.0).max(Vec2::ZERO);
        ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(pos2(at.x, at.y)));
    }
}

impl eframe::App for App {
    /// The window itself is transparent; every screen paints its own background.
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0; 4]
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Closing the window locks the safe (the explorer finishes saving first).
        if ctx.input(|i| i.viewport().close_requested()) {
            if let Screen::Open(ex) = &mut self.screen {
                if !ex.ready_to_close(ctx) {
                    ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                }
            }
        }
        let frame = egui::Frame::new().fill(theme::CANVAS).inner_margin(egui::Margin::symmetric(24, 18));
        if let Screen::Open(ex) = &mut self.screen {
            ex.show(ctx);
            return;
        }
        let which = match &self.screen {
            Screen::Welcome => 0,
            Screen::Create(_) => 1,
            Screen::Creating(_) => 2,
            Screen::Unlock(_) => 3,
            Screen::Done => 5,
            Screen::NotSetUp => 6,
            Screen::Open(_) => 4,
        };
        let frame = if matches!(which, 3 | 6) && !self.setup { egui::Frame::NONE } else { frame };
        egui::CentralPanel::default().frame(frame).show(ctx, |ui| match which {
            0 => self.welcome(ui),
            1 => self.create_form(ui),
            2 => self.creating(ui),
            3 => self.unlock(ui, ctx),
            5 => self.message(ui, ctx, "Your safe is ready.", "Open UniSafe from the Start Menu and enter a password.", true),
            6 => {
                vault::glass(ui, ctx, true);
                self.message(ui, ctx, "UniSafe isn't set up.", "Run the UniSafe installer again.", true)
            }
            _ => {}
        });
    }
}

// ---------- helpers ----------

fn draw_logo(ui: &mut egui::Ui, logo: &egui::TextureHandle, height: f32) {
    let size = logo.size_vec2() * (height / logo.size_vec2().y);
    ui.vertical_centered(|ui| ui.add(egui::Image::new((logo.id(), size))));
}

fn centered_column(ui: &mut egui::Ui, width: f32, add: impl FnOnce(&mut egui::Ui)) {
    let full = ui.available_width();
    let w = width.min(full);
    ui.horizontal_top(|ui| {
        ui.add_space(((full - w) / 2.0).max(0.0));
        ui.vertical(|ui| {
            ui.set_width(w);
            add(ui);
        });
    });
}

fn heading(ui: &mut egui::Ui, title: &str) {
    ui.vertical_centered(|ui| ui.label(RichText::new(title).font(text::semibold(22.0)).color(theme::TEXT)));
}

fn step(ui: &mut egui::Ui, n: &str, title: &str) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(24.0), egui::Sense::hover());
        ui.painter().circle(rect.center(), 11.0, theme::RAISED, Stroke::new(1.0_f32, theme::GOLD));
        ui.painter().text(rect.center(), Align2::CENTER_CENTER, n, text::semibold(13.0), theme::GOLD_BRIGHT);
        ui.label(RichText::new(title).font(text::semibold(16.0)).color(theme::TEXT));
    });
    ui.add_space(4.0);
}

fn size_field(ui: &mut egui::Ui, label: &str, value: &mut String) {
    ui.label(RichText::new(label).color(theme::TEXT));
    ui.add(egui::TextEdit::singleline(value).desired_width(70.0).font(text::regular(14.0)));
    ui.label(RichText::new("GB").color(theme::MUTED));
}

fn password_field(ui: &mut egui::Ui, value: &mut String, hint: &str, show: bool, width: f32) -> egui::Response {
    ui.add(
        egui::TextEdit::singleline(value)
            .password(!show)
            .hint_text(RichText::new(hint).color(theme::MUTED))
            .font(text::regular(15.0))
            .margin(vec2(10.0, 10.0))
            .desired_width(width),
    )
}

pub fn parse_gb(s: &str) -> Option<u64> {
    let v: f64 = s.trim().replace(',', ".").parse().ok()?;
    (v > 0.0 && v <= 64_000.0).then(|| (v * GB as f64) as u64)
}

fn validate(form: &CreateForm, sizes: [Option<u64>; 2], free: Option<u64>) -> Result<(PathBuf, [u64; 2], [String; 3]), String> {
    let folder = form.folder.as_ref().ok_or("Choose the folder where the safe should be kept.")?;
    let path = folder.join(SAFE_NAME);
    if path.exists() {
        return Err(format!("There is already a safe in that folder ({SAFE_NAME}). Choose another folder."));
    }
    let (Some(a), Some(b)) = (sizes[0], sizes[1]) else { return Err("Enter the size of each section in GB, for example 10.".into()) };
    if let Some(free) = free {
        if safe::file_size([a, b]) + GB / 4 > free {
            return Err("The safe doesn't fit on that drive. Choose smaller sizes or another drive.".into());
        }
    }
    let pw = &form.pw;
    for (i, name) in ["section 1", "section 2", "the wipe password"].iter().enumerate() {
        if pw[i * 2].is_empty() {
            return Err(format!("Enter a password for {name}."));
        }
        if pw[i * 2] != pw[i * 2 + 1] {
            return Err(format!("The two entries for {name} don't match."));
        }
    }
    if pw[0] == pw[2] || pw[0] == pw[4] || pw[2] == pw[4] {
        return Err("The three passwords must all be different.".into());
    }
    if !form.understood {
        return Err("Tick the box to confirm that a forgotten password can't be recovered.".into());
    }
    Ok((path, [a, b], [pw[0].clone(), pw[2].clone(), pw[4].clone()]))
}

fn nice_wait(secs: u64) -> String {
    if secs >= 60 {
        format!("{} min {:02} s", secs / 60, secs % 60)
    } else {
        format!("{secs} s")
    }
}

/// Free space on the drive holding `path`.
pub fn disk_free(path: &Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
    let mut free = 0u64;
    let ok = unsafe { GetDiskFreeSpaceExW(wide.as_ptr(), &mut free, std::ptr::null_mut(), std::ptr::null_mut()) };
    (ok != 0).then_some(free)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_parse_in_gb() {
        assert_eq!(parse_gb("10"), Some(10 * GB));
        assert_eq!(parse_gb("0,5"), Some(GB / 2));
        assert_eq!(parse_gb("0"), None);
        assert_eq!(parse_gb("abc"), None);
    }

    #[test]
    fn the_form_checks_passwords() {
        let mut f = CreateForm { folder: Some(std::env::temp_dir().join("unisafe-test-nonexistent")), understood: true, ..Default::default() };
        let sizes = [Some(GB), Some(GB)];
        f.pw = ["a".into(), "a".into(), "b".into(), "b".into(), "c".into(), "c".into()];
        assert!(validate(&f, sizes, None).is_ok());
        f.pw[3] = "x".into();
        assert!(validate(&f, sizes, None).unwrap_err().contains("don't match"));
        f.pw = ["a".into(), "a".into(), "a".into(), "a".into(), "c".into(), "c".into()];
        assert!(validate(&f, sizes, None).unwrap_err().contains("different"));
        f.understood = false;
        f.pw = ["a".into(), "a".into(), "b".into(), "b".into(), "c".into(), "c".into()];
        assert!(validate(&f, sizes, None).unwrap_err().contains("Tick"));
    }
}
