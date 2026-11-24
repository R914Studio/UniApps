//! The open safe: an Explorer-style window with folders, list and thumbnail
//! views, adding (drag in, Add files, paste), exporting, renaming, deleting,
//! and Settings (make the safe bigger). While it's open the safe is also a
//! drive letter (see drive.rs). Closing the window locks the safe.

use crate::fs::{Entry, Fs, FsError, Id, ROOT};
use crate::icons::{self, Icon};
use crate::theme::{self, Look};
use crate::transfer::{self, Job};
use crate::drive::Drive;
use crate::{clipboard, text, GB};
use eframe::egui::{self, pos2, vec2, Align, Align2, Color32, Layout, Rect, RichText, Sense, Stroke, StrokeKind, Vec2};
use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const ROW: f32 = 34.0;
const TILE: f32 = 150.0;
const IMAGE_EXTS: &[&str] = &["jpg", "jpeg", "png", "gif", "webp", "bmp"];
const MAX_THUMB_SOURCE: u64 = 60 << 20;

#[derive(PartialEq, Clone, Copy)]
enum View {
    List,
    Grid,
}

enum Dialog {
    NewFolder(String),
    Rename(Id, String),
    Delete(Vec<Id>),
    /// After adding: "Delete the originals?"
    Originals(Vec<PathBuf>),
    Settings(String),
    Message(String),
    /// Closing while files are open in other programs.
    StillOpen(usize),
}

/// What happens when the running job ends.
enum After {
    Nothing,
    AskOriginals,
    ShredOriginals,
}

pub struct Explorer {
    fs: Arc<Mutex<Fs>>,
    safe_path: PathBuf,
    dir: Id,
    entries: Vec<Entry>,
    refresh: bool,
    refreshed: Instant,
    selected: BTreeSet<Id>,
    anchor: Option<Id>,
    view: View,
    dialog: Option<Dialog>,
    job: Option<(Job, After)>,
    thumbs: HashMap<Id, Option<egui::TextureHandle>>,
    thumb_tx: Sender<Id>,
    thumb_rx: Receiver<(Id, Option<egui::ColorImage>)>,
    stop: Arc<AtomicBool>,
    /// Locking: `Some(done)` once closing has started.
    closing: Option<Arc<AtomicBool>>,
    /// The safe as a drive letter, while it's open.
    drive: Option<Drive>,
    drive_error: String,
    /// Close even though files are still open elsewhere.
    force_close: bool,
    focus_dialog: bool,
}

impl Explorer {
    pub fn new(fs: Fs, safe_path: PathBuf, ctx: &egui::Context) -> Self {
        let fs = Arc::new(Mutex::new(fs));
        let stop = Arc::new(AtomicBool::new(false));
        // Maintenance: save changes and scrub freed space in the background.
        {
            let (fs, stop) = (fs.clone(), stop.clone());
            std::thread::spawn(move || {
                while !stop.load(Ordering::Relaxed) {
                    std::thread::sleep(Duration::from_millis(300));
                    let mut f = fs.lock().unwrap();
                    let _ = f.commit();
                    let _ = f.scrub_some(8);
                }
            });
        }
        // Thumbnails: decrypted and decoded in memory only, never written anywhere.
        let (thumb_tx, rx) = channel::<Id>();
        let (tx, thumb_rx) = channel();
        {
            let (fs, ctx) = (fs.clone(), ctx.clone());
            std::thread::spawn(move || {
                while let Ok(id) = rx.recv() {
                    let image = thumbnail(&fs, id);
                    if tx.send((id, image)).is_err() {
                        return;
                    }
                    ctx.request_repaint();
                }
            });
        }
        let (drive, drive_error) = match Drive::mount(fs.clone()) {
            Ok(d) => (Some(d), String::new()),
            Err(e) => (None, e),
        };
        Explorer {
            drive,
            drive_error,
            force_close: false,
            fs,
            safe_path,
            dir: ROOT,
            entries: Vec::new(),
            refresh: true,
            refreshed: Instant::now(),
            selected: BTreeSet::new(),
            anchor: None,
            view: View::List,
            dialog: None,
            job: None,
            thumbs: HashMap::new(),
            thumb_tx,
            thumb_rx,
            stop,
            closing: None,
            focus_dialog: false,
        }
    }

    /// Called when the window is asked to close: finishes saving and
    /// scrubbing first. Returns true once it may close.
    pub fn ready_to_close(&mut self, ctx: &egui::Context) -> bool {
        if let Some(done) = &self.closing {
            return done.load(Ordering::Relaxed);
        }
        if self.job.is_some() {
            self.dialog = Some(Dialog::Message("Wait until the current task has finished, then close the window.".into()));
            return false;
        }
        let open = self.drive.as_ref().map_or(0, |d| d.open_files());
        if open > 0 && !self.force_close {
            self.dialog = Some(Dialog::StillOpen(open));
            return false;
        }
        if let Some(mut d) = self.drive.take() {
            d.unmount();
        }
        let done = Arc::new(AtomicBool::new(false));
        self.closing = Some(done.clone());
        self.stop.store(true, Ordering::Relaxed);
        self.thumbs.clear();
        let (fs, ctx) = (self.fs.clone(), ctx.clone());
        std::thread::spawn(move || {
            {
                let mut f = fs.lock().unwrap();
                let _ = f.commit();
                let _ = f.scrub_all();
            }
            done.store(true, Ordering::Relaxed);
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            ctx.request_repaint();
        });
        false
    }

    fn reload(&mut self) {
        let f = self.fs.lock().unwrap();
        if f.node(self.dir).is_err() {
            self.dir = ROOT;
        }
        self.entries = f.list(self.dir).unwrap_or_default();
        drop(f);
        let ids: BTreeSet<Id> = self.entries.iter().map(|e| e.id).collect();
        self.selected.retain(|id| ids.contains(id));
        self.refresh = false;
        self.refreshed = Instant::now();
    }

    fn go(&mut self, dir: Id) {
        self.dir = dir;
        self.selected.clear();
        self.anchor = None;
        self.refresh = true;
    }

    fn run(&mut self, result: Result<(), FsError>) {
        let _ = self.fs.lock().unwrap().commit();
        if let Err(e) = result {
            self.dialog = Some(Dialog::Message(e.to_string()));
        }
        self.refresh = true;
    }

    fn add(&mut self, paths: Vec<PathBuf>, after: After, ctx: &egui::Context) {
        if paths.is_empty() || self.job.is_some() {
            return;
        }
        let job = transfer::import(self.fs.clone(), paths, self.dir, ctx.clone());
        self.job = Some((job, after));
    }

    fn export(&mut self, ctx: &egui::Context) {
        if self.selected.is_empty() || self.job.is_some() {
            return;
        }
        if let Some(dest) = rfd::FileDialog::new().set_title("Export to which folder?").pick_folder() {
            let job = transfer::export(self.fs.clone(), self.selected.iter().copied().collect(), dest, ctx.clone());
            self.job = Some((job, After::Nothing));
        }
    }

    pub fn show(&mut self, ctx: &egui::Context) {
        if self.refresh || self.refreshed.elapsed() > Duration::from_secs(2) {
            self.reload();
        }
        while let Ok((id, image)) = self.thumb_rx.try_recv() {
            let tex = image.map(|i| ctx.load_texture(format!("thumb-{id}"), i, egui::TextureOptions::LINEAR));
            self.thumbs.insert(id, tex);
        }
        self.finish_job(ctx);
        if self.closing.is_some() {
            egui::CentralPanel::default().frame(egui::Frame::new().fill(theme::CANVAS)).show(ctx, |ui| {
                let r = ui.max_rect();
                ui.put(Rect::from_center_size(r.center() - vec2(0.0, 20.0), Vec2::splat(28.0)), egui::Spinner::new().size(28.0).color(theme::GOLD));
                ui.painter().text(r.center() + vec2(0.0, 20.0), Align2::CENTER_CENTER, "Locking…", text::regular(15.0), theme::MUTED);
            });
            return;
        }

        // Files dropped onto the window go into the open folder.
        let dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().filter_map(|f| f.path.clone()).collect());
        if !dropped.is_empty() {
            self.add(dropped, After::AskOriginals, ctx);
        }
        if self.dialog.is_none() && self.job.is_none() && !ctx.wants_keyboard_input() {
            self.shortcuts(ctx);
        }

        self.toolbar(ctx);
        self.status_bar(ctx);
        egui::CentralPanel::default().frame(egui::Frame::new().fill(theme::CANVAS).inner_margin(egui::Margin::symmetric(16, 10))).show(ctx, |ui| {
            if self.entries.is_empty() {
                let r = ui.max_rect();
                icons::paint(ui.painter(), Rect::from_center_size(r.center() - vec2(0.0, 40.0), Vec2::splat(40.0)), Icon::Folder, theme::MUTED);
                ui.painter().text(
                    r.center() + vec2(0.0, 10.0),
                    Align2::CENTER_CENTER,
                    "This folder is empty. Drag files here, press Ctrl+V, or use Add files.",
                    text::regular(15.0),
                    theme::MUTED,
                );
                ui.interact(r, ui.id().with("empty"), Sense::click()).context_menu(|ui| self.background_menu(ui, ctx));
                return;
            }
            match self.view {
                View::List => self.list_view(ui, ctx),
                View::Grid => self.grid_view(ui, ctx),
            }
        });
        self.dialogs(ctx);
        self.job_window(ctx);
    }

    fn shortcuts(&mut self, ctx: &egui::Context) {
        let (del, f2, back, enter, all, paste, ctrl) = ctx.input(|i| {
            (
                i.key_pressed(egui::Key::Delete),
                i.key_pressed(egui::Key::F2),
                i.key_pressed(egui::Key::Backspace),
                i.key_pressed(egui::Key::Enter),
                i.modifiers.command && i.key_pressed(egui::Key::A),
                i.events.iter().any(|e| matches!(e, egui::Event::Paste(_))) || (i.modifiers.command && i.key_pressed(egui::Key::V)),
                i.modifiers.command,
            )
        });
        let _ = ctrl;
        if del && !self.selected.is_empty() {
            self.dialog = Some(Dialog::Delete(self.selected.iter().copied().collect()));
        }
        if f2 && self.selected.len() == 1 {
            self.start_rename();
        }
        if back && self.dir != ROOT {
            let parent = self.fs.lock().unwrap().node(self.dir).map_or(ROOT, |n| n.parent);
            self.go(parent);
        }
        if enter && self.selected.len() == 1 {
            let id = *self.selected.iter().next().unwrap();
            self.open(id);
        }
        if all {
            self.selected = self.entries.iter().map(|e| e.id).collect();
        }
        if paste {
            self.paste(ctx);
        }
        let (copy, cut) = ctx.input(|i| {
            (i.events.iter().any(|e| matches!(e, egui::Event::Copy)), i.events.iter().any(|e| matches!(e, egui::Event::Cut)))
        });
        if copy || cut {
            self.copy_out(cut);
        }
    }

    fn paste(&mut self, ctx: &egui::Context) {
        match clipboard::files() {
            Some((paths, cut)) => self.add(paths, if cut { After::ShredOriginals } else { After::Nothing }, ctx),
            None => {}
        }
    }

    fn open(&mut self, id: Id) {
        let dir = self.fs.lock().unwrap().node(id).map(|n| n.dir).unwrap_or(false);
        if dir {
            self.go(id);
        } else if let Some(p) = self.drive_path(id) {
            // Opens in the file's usual program, straight from the safe's drive.
            let _ = std::process::Command::new("explorer").arg(p).spawn();
        } else {
            self.dialog = Some(Dialog::Message(format!("The file can't be opened: {} Use Export instead.", self.drive_error)));
        }
    }

    /// Where `id` is on the safe's drive, e.g. `S:\Photos\a.jpg`.
    fn drive_path(&self, id: Id) -> Option<PathBuf> {
        let d = self.drive.as_ref()?;
        let p = self.fs.lock().unwrap().path_of(id);
        Some(PathBuf::from(format!("{}:{}", d.letter, p)))
    }

    /// Copy or cut the selection for pasting in Explorer (from the drive).
    fn copy_out(&mut self, cut: bool) {
        let paths: Vec<PathBuf> = self.selected.iter().filter_map(|&id| self.drive_path(id)).collect();
        if paths.is_empty() {
            if self.drive.is_none() && !self.selected.is_empty() {
                self.dialog = Some(Dialog::Message(format!("Copying out needs the safe's drive: {} Use Export instead.", self.drive_error)));
            }
            return;
        }
        clipboard::set_files(&paths, cut);
    }

    fn start_rename(&mut self) {
        if let Some(&id) = self.selected.iter().next() {
            if let Some(e) = self.entries.iter().find(|e| e.id == id) {
                self.dialog = Some(Dialog::Rename(id, e.name.clone()));
                self.focus_dialog = true;
            }
        }
    }

    // ---------- Toolbar and status ----------

    fn toolbar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("toolbar")
            .frame(egui::Frame::new().fill(theme::SURFACE).inner_margin(egui::Margin::symmetric(14, 10)).stroke(Stroke::new(1.0_f32, theme::BORDER)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    let up = icon_button(ui, Icon::Up, "Up one folder (Backspace)", self.dir != ROOT);
                    if up.clicked() {
                        let parent = self.fs.lock().unwrap().node(self.dir).map_or(ROOT, |n| n.parent);
                        self.go(parent);
                    }
                    ui.add_space(6.0);
                    self.breadcrumbs(ui);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        if icon_button(ui, Icon::Gear, "Settings", true).clicked() {
                            self.dialog = Some(Dialog::Settings(String::new()));
                        }
                        if let Some(letter) = self.drive.as_ref().map(|d| d.letter) {
                            if icon_button(ui, Icon::Drive, &format!("Show the safe in Explorer (drive {letter}:)"), true).clicked() {
                                let _ = std::process::Command::new("explorer").arg(format!("{letter}:\\")).spawn();
                            }
                        }
                        let (icon, tip, next) = if self.view == View::List { (Icon::Grid, "Thumbnails", View::Grid) } else { (Icon::List, "List", View::List) };
                        if icon_button(ui, icon, tip, true).clicked() {
                            self.view = next;
                        }
                        ui.add_space(8.0);
                        let some = !self.selected.is_empty();
                        if icon_button(ui, Icon::Trash, "Delete (Del)", some).clicked() {
                            self.dialog = Some(Dialog::Delete(self.selected.iter().copied().collect()));
                        }
                        if icon_button(ui, Icon::Rename, "Rename (F2)", self.selected.len() == 1).clicked() {
                            self.start_rename();
                        }
                        if icon_button(ui, Icon::Export, "Export a copy out of the safe", some).clicked() {
                            self.export(ctx);
                        }
                        ui.add_space(8.0);
                        if theme::action_button(ui, vec2(120.0, 34.0), "Add files", Look::Primary, None, self.job.is_none()).clicked() {
                            if let Some(files) = rfd::FileDialog::new().set_title("Add files to the safe").pick_files() {
                                self.add(files, After::AskOriginals, ctx);
                            }
                        }
                        if icon_button(ui, Icon::NewFolder, "New folder", true).clicked() {
                            self.dialog = Some(Dialog::NewFolder(String::new()));
                            self.focus_dialog = true;
                        }
                    });
                });
            });
    }

    fn breadcrumbs(&mut self, ui: &mut egui::Ui) {
        let mut chain = Vec::new();
        {
            let f = self.fs.lock().unwrap();
            let mut cur = self.dir;
            while cur != ROOT {
                let Ok(n) = f.node(cur) else { break };
                chain.push((cur, n.name.clone()));
                cur = n.parent;
            }
        }
        chain.push((ROOT, "Safe".to_string()));
        chain.reverse();
        let last = chain.len() - 1;
        for (i, (id, name)) in chain.into_iter().enumerate() {
            if i > 0 {
                ui.label(RichText::new("›").color(theme::MUTED));
            }
            let color = if i == last { theme::TEXT } else { theme::MUTED };
            let label = ui.add(egui::Label::new(RichText::new(text::display(&name)).font(text::semibold(14.0)).color(color)).sense(Sense::click()));
            if i != last && label.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                self.go(id);
            }
        }
    }

    fn status_bar(&mut self, ctx: &egui::Context) {
        let (free, cap) = {
            let f = self.fs.lock().unwrap();
            (f.free_bytes(), f.capacity_bytes())
        };
        egui::TopBottomPanel::bottom("status")
            .frame(egui::Frame::new().fill(theme::SURFACE).inner_margin(egui::Margin::symmetric(16, 7)).stroke(Stroke::new(1.0_f32, theme::BORDER)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let n = self.entries.len();
                    let sel = if self.selected.is_empty() { String::new() } else { format!(" · {} selected", self.selected.len()) };
                    ui.label(RichText::new(format!("{n} item{}{sel}", if n == 1 { "" } else { "s" })).color(theme::MUTED).size(13.0));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(RichText::new(format!("{} free of {}", size(free), size(cap))).color(theme::MUTED).size(13.0));
                        match &self.drive {
                            Some(d) => {
                                ui.label(RichText::new(format!("Open as drive {}:   ·", d.letter)).color(theme::MUTED).size(13.0));
                            }
                            None => {
                                ui.label(RichText::new("No drive letter   ·").color(theme::GOLD_BRIGHT).size(13.0)).on_hover_text(&self.drive_error);
                            }
                        }
                    });
                });
            });
    }

    // ---------- The files ----------

    fn click(&mut self, id: Id, resp: &egui::Response, ui: &egui::Ui) {
        let m = ui.input(|i| i.modifiers);
        if resp.clicked() {
            if m.command {
                if !self.selected.remove(&id) {
                    self.selected.insert(id);
                }
                self.anchor = Some(id);
            } else if m.shift && self.anchor.is_some() {
                let order: Vec<Id> = self.entries.iter().map(|e| e.id).collect();
                let a = order.iter().position(|&x| Some(x) == self.anchor).unwrap_or(0);
                let b = order.iter().position(|&x| x == id).unwrap_or(0);
                self.selected = order[a.min(b)..=a.max(b)].iter().copied().collect();
            } else {
                self.selected = [id].into();
                self.anchor = Some(id);
            }
        }
        if resp.secondary_clicked() && !self.selected.contains(&id) {
            self.selected = [id].into();
            self.anchor = Some(id);
        }
        if resp.double_clicked() {
            self.open(id);
        }
    }

    fn item_menu(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        if ui.button("Open").clicked() {
            if let Some(&id) = self.selected.iter().next() {
                self.open(id);
            }
            ui.close_menu();
        }
        if ui.add_enabled(self.selected.len() == 1, egui::Button::new("Rename")).clicked() {
            self.start_rename();
            ui.close_menu();
        }
        if ui.button("Copy").clicked() {
            self.copy_out(false);
            ui.close_menu();
        }
        if ui.button("Cut").clicked() {
            self.copy_out(true);
            ui.close_menu();
        }
        if ui.button("Export…").clicked() {
            self.export(ctx);
            ui.close_menu();
        }
        ui.separator();
        if ui.button("Delete").clicked() {
            self.dialog = Some(Dialog::Delete(self.selected.iter().copied().collect()));
            ui.close_menu();
        }
    }

    fn background_menu(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        if ui.button("New folder").clicked() {
            self.dialog = Some(Dialog::NewFolder(String::new()));
            self.focus_dialog = true;
            ui.close_menu();
        }
        if ui.add_enabled(clipboard::files().is_some(), egui::Button::new("Paste")).clicked() {
            self.paste(ctx);
            ui.close_menu();
        }
    }

    fn list_view(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let w = ui.available_width();
        let (name_w, size_w) = (w - 300.0, 110.0);
        let header = ui.allocate_exact_size(vec2(w, 26.0), Sense::hover()).0;
        let p = ui.painter();
        p.text(header.left_center() + vec2(40.0, 0.0), Align2::LEFT_CENTER, "Name", text::semibold(12.5), theme::MUTED);
        p.text(pos2(header.left() + name_w + size_w, header.center().y), Align2::RIGHT_CENTER, "Size", text::semibold(12.5), theme::MUTED);
        p.text(pos2(header.left() + name_w + size_w + 30.0, header.center().y), Align2::LEFT_CENTER, "Modified", text::semibold(12.5), theme::MUTED);
        p.hline(header.x_range(), header.bottom(), Stroke::new(1.0_f32, theme::BORDER));
        let entries = self.entries.clone();
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for e in &entries {
                let (rect, resp) = ui.allocate_exact_size(vec2(w, ROW), Sense::click());
                let selected = self.selected.contains(&e.id);
                let p = ui.painter();
                if selected {
                    p.rect(rect.shrink2(vec2(0.0, 1.0)), 6, theme::RAISED, Stroke::new(1.5_f32, theme::GOLD), StrokeKind::Inside);
                } else if resp.hovered() {
                    p.rect_filled(rect.shrink2(vec2(0.0, 1.0)), 6, theme::HOVER);
                }
                let icon = kind_icon(e);
                let color = if e.dir { theme::GOLD } else { theme::MUTED };
                icons::paint(p, Rect::from_center_size(rect.left_center() + vec2(20.0, 0.0), Vec2::splat(18.0)), icon, color);
                let name = text::display(&e.name).into_owned();
                let g = p.layout_no_wrap(name, text::regular(14.0), theme::TEXT);
                let clip = Rect::from_min_max(rect.min + vec2(40.0, 0.0), pos2(rect.left() + name_w - 10.0, rect.bottom()));
                p.with_clip_rect(clip).galley(pos2(clip.left(), rect.center().y - g.size().y / 2.0), g, theme::TEXT);
                if !e.dir {
                    p.text(pos2(rect.left() + name_w + size_w, rect.center().y), Align2::RIGHT_CENTER, size(e.size), text::regular(13.0), theme::MUTED);
                }
                p.text(pos2(rect.left() + name_w + size_w + 30.0, rect.center().y), Align2::LEFT_CENTER, when(e.modified), text::regular(13.0), theme::MUTED);
                self.click(e.id, &resp, ui);
                resp.context_menu(|ui| self.item_menu(ui, ctx));
            }
            let rest = ui.available_rect_before_wrap();
            if rest.height() > 0.0 {
                let r = ui.interact(rest, ui.id().with("background"), Sense::click());
                if r.clicked() {
                    self.selected.clear();
                }
                r.context_menu(|ui| self.background_menu(ui, ctx));
            }
        });
    }

    fn grid_view(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let w = ui.available_width();
        let cols = ((w + 12.0) / (TILE + 12.0)).floor().max(1.0) as usize;
        let entries = self.entries.clone();
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            for row in entries.chunks(cols) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;
                    for e in row {
                        let (rect, resp) = ui.allocate_exact_size(vec2(TILE, TILE + 34.0), Sense::click());
                        let selected = self.selected.contains(&e.id);
                        let p = ui.painter().clone();
                        let (fill, line) = if selected { (theme::RAISED, theme::GOLD) } else if resp.hovered() { (theme::HOVER, Color32::TRANSPARENT) } else { (theme::SURFACE, Color32::TRANSPARENT) };
                        p.rect(rect, 10, fill, Stroke::new(1.5_f32, line), StrokeKind::Inside);
                        let pic = Rect::from_min_size(rect.min + vec2(8.0, 8.0), Vec2::splat(TILE - 16.0));
                        let is_image = !e.dir && e.size <= MAX_THUMB_SOURCE && IMAGE_EXTS.contains(&ext(&e.name).as_str());
                        match self.thumbs.get(&e.id) {
                            Some(Some(tex)) => theme::image_cover(&p, pic, tex, egui::CornerRadius::same(6)),
                            Some(None) | None => {
                                if is_image && !self.thumbs.contains_key(&e.id) {
                                    self.thumbs.insert(e.id, None);
                                    let _ = self.thumb_tx.send(e.id);
                                }
                                let color = if e.dir { theme::GOLD } else { theme::MUTED };
                                icons::paint(&p, Rect::from_center_size(pic.center(), Vec2::splat(48.0)), kind_icon(e), color);
                            }
                        }
                        let name = theme_fit(&p, &e.name, TILE - 14.0);
                        p.galley(pos2(rect.left() + 7.0, pic.bottom() + 8.0), name, theme::TEXT);
                        self.click(e.id, &resp, ui);
                        resp.context_menu(|ui| self.item_menu(ui, ctx));
                    }
                });
                ui.add_space(12.0);
            }
            let rest = ui.available_rect_before_wrap();
            if rest.height() > 0.0 {
                let r = ui.interact(rest, ui.id().with("background"), Sense::click());
                if r.clicked() {
                    self.selected.clear();
                }
                r.context_menu(|ui| self.background_menu(ui, ctx));
            }
        });
    }

    // ---------- Dialogs ----------

    fn dialogs(&mut self, ctx: &egui::Context) {
        let Some(dialog) = &mut self.dialog else { return };
        let mut close = false;
        let mut action: Option<Box<dyn FnOnce(&mut Explorer, &egui::Context)>> = None;
        let focus = std::mem::take(&mut self.focus_dialog);
        egui::Modal::new(egui::Id::new("dialog")).show(ctx, |ui| {
            ui.set_width(420.0);
            match dialog {
                Dialog::NewFolder(_) | Dialog::Rename(..) => {
                    let target = if let Dialog::Rename(id, _) = dialog { Some(*id) } else { None };
                    let new = target.is_none();
                    title(ui, if new { "New folder" } else { "Rename" });
                    let (Dialog::NewFolder(name) | Dialog::Rename(_, name)) = dialog else { unreachable!() };
                    let resp = ui.add(egui::TextEdit::singleline(name).desired_width(f32::INFINITY).font(text::regular(15.0)).margin(vec2(8.0, 8.0)));
                    if focus {
                        resp.request_focus();
                    }
                    let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    let (ok, cancel) = buttons(ui, if new { "Create" } else { "Rename" }, true);
                    if ok || enter {
                        let name = name.trim().to_string();
                        action = Some(Box::new(move |ex: &mut Explorer, _| {
                            let dir = ex.dir;
                            let result = {
                                let mut f = ex.fs.lock().unwrap();
                                match target {
                                    None => f.mkdir(dir, &name).map(|_| ()),
                                    Some(id) => f.rename(id, dir, &name, false),
                                }
                            };
                            ex.run(result);
                        }));
                        close = true;
                    }
                    close |= cancel;
                }
                Dialog::Delete(ids) => {
                    let n = ids.len();
                    title(ui, &format!("Delete {}?", if n == 1 { "this item".to_string() } else { format!("{n} items") }));
                    body(ui, "They're removed from the safe and their space is overwritten. This can't be undone.");
                    let (ok, cancel) = buttons(ui, "Delete", true);
                    if ok {
                        let ids = ids.clone();
                        action = Some(Box::new(move |ex: &mut Explorer, _| {
                            let result = {
                                let mut f = ex.fs.lock().unwrap();
                                ids.iter().try_for_each(|&id| f.remove_all(id))
                            };
                            ex.thumbs.retain(|id, _| !ids.contains(id));
                            ex.run(result);
                        }));
                        close = true;
                    }
                    close |= cancel;
                }
                Dialog::Originals(paths) => {
                    title(ui, "Delete the originals?");
                    let n = paths.len();
                    body(
                        ui,
                        &format!(
                            "{} now in the safe. Delete the original{} outside the safe? They're overwritten first so they can't be recovered.",
                            if n == 1 { "The file is".to_string() } else { format!("{n} items are") },
                            if n == 1 { "" } else { "s" }
                        ),
                    );
                    let (ok, cancel) = buttons_labeled(ui, "Delete originals", "Keep");
                    if ok {
                        let paths = paths.clone();
                        action = Some(Box::new(move |ex: &mut Explorer, ctx| {
                            ex.job = Some((transfer::shred(paths, ctx.clone()), After::Nothing));
                        }));
                        close = true;
                    }
                    close |= cancel;
                }
                Dialog::Settings(grow) => {
                    title(ui, "Settings");
                    let (free, cap) = {
                        let f = self.fs.lock().unwrap();
                        (f.free_bytes(), f.capacity_bytes())
                    };
                    body(ui, &format!("Safe file: {}", self.safe_path.display()));
                    body(ui, &format!("This safe: {} free of {}", size(free), size(cap)));
                    ui.add_space(8.0);
                    ui.label(RichText::new("Make this safe bigger").font(text::semibold(14.0)).color(theme::TEXT));
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Add").color(theme::TEXT));
                        ui.add(egui::TextEdit::singleline(grow).desired_width(70.0).hint_text("5"));
                        ui.label(RichText::new("GB").color(theme::MUTED));
                    });
                    body(ui, "Safes can grow but never shrink. The other safe isn't affected.");
                    let (ok, cancel) = buttons_labeled(ui, "Make bigger", "Close");
                    if ok {
                        match crate::app::parse_gb(grow) {
                            Some(bytes) => {
                                let enough = self.safe_path.parent().and_then(crate::app::disk_free).is_none_or(|f| f > bytes + GB / 4);
                                if enough {
                                    action = Some(Box::new(move |ex: &mut Explorer, ctx| ex.grow(bytes, ctx)));
                                    close = true;
                                } else {
                                    *grow = String::new();
                                }
                            }
                            None => *grow = String::new(),
                        }
                    }
                    close |= cancel;
                }
                Dialog::StillOpen(n) => {
                    title(ui, "Files are still open");
                    body(
                        ui,
                        &format!(
                            "{n} file{} from the safe {} still open in other programs. Save and close {} first, \
                             or lock anyway (unsaved changes in {} may be lost).",
                            if *n == 1 { "" } else { "s" },
                            if *n == 1 { "is" } else { "are" },
                            if *n == 1 { "it" } else { "them" },
                            if *n == 1 { "it" } else { "them" },
                        ),
                    );
                    let (ok, cancel) = buttons_labeled(ui, "Lock anyway", "Cancel");
                    if ok {
                        action = Some(Box::new(|ex: &mut Explorer, ctx| {
                            ex.force_close = true;
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }));
                        close = true;
                    }
                    close |= cancel;
                }
                Dialog::Message(msg) => {
                    body(ui, msg);
                    let (ok, _) = buttons_labeled(ui, "OK", "");
                    close |= ok;
                }
            }
            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                close = true;
            }
        });
        if close {
            self.dialog = None;
        }
        if let Some(a) = action {
            a(self, ctx);
        }
    }

    fn grow(&mut self, bytes: u64, ctx: &egui::Context) {
        let state: Job = Arc::new(Mutex::new(transfer::JobState { title: "Making the safe bigger".into(), total: 1000, ..Default::default() }));
        let (st, fs, ctx2) = (state.clone(), self.fs.clone(), ctx.clone());
        std::thread::spawn(move || {
            let result = fs.lock().unwrap().grow(bytes, &mut |p| {
                st.lock().unwrap().done = (p * 1000.0) as u64;
                ctx2.request_repaint();
            });
            let mut s = st.lock().unwrap();
            if let Err(e) = result {
                s.error = Some(e.to_string());
            }
            s.finished = true;
            ctx2.request_repaint();
        });
        self.job = Some((state, After::Nothing));
    }

    fn job_window(&mut self, ctx: &egui::Context) {
        let Some((job, _)) = &self.job else { return };
        let s = job.lock().unwrap();
        let fraction = if s.total > 0 { s.done as f32 / s.total as f32 } else { 0.0 };
        let (title_text, current) = (s.title.clone(), s.current.clone());
        drop(s);
        egui::Modal::new(egui::Id::new("job")).show(ctx, |ui| {
            ui.set_width(420.0);
            title(ui, &format!("{title_text}…"));
            ui.add(egui::ProgressBar::new(fraction).desired_height(8.0).fill(theme::GOLD));
            ui.add_space(4.0);
            let line = if current.is_empty() { format!("{:.0}%", fraction * 100.0) } else { format!("{:.0}% · {}", fraction * 100.0, text::display(&current)) };
            ui.add(egui::Label::new(RichText::new(line).color(theme::MUTED).size(13.0)).truncate());
        });
    }

    fn finish_job(&mut self, ctx: &egui::Context) {
        let Some((job, _)) = &self.job else { return };
        if !job.lock().unwrap().finished {
            return;
        }
        let (job, after) = self.job.take().unwrap();
        let s = job.lock().unwrap();
        self.refresh = true;
        if let Some(e) = &s.error {
            self.dialog = Some(Dialog::Message(e.clone()));
            return;
        }
        let imported = s.imported.clone();
        drop(s);
        match after {
            After::AskOriginals if !imported.is_empty() => self.dialog = Some(Dialog::Originals(imported)),
            After::ShredOriginals if !imported.is_empty() => self.job = Some((transfer::shred(imported, ctx.clone()), After::Nothing)),
            _ => {}
        }
    }
}

// ---------- helpers ----------

fn thumbnail(fs: &Arc<Mutex<Fs>>, id: Id) -> Option<egui::ColorImage> {
    let bytes = {
        let mut f = fs.lock().unwrap();
        let size = f.node(id).ok()?.size;
        if size > MAX_THUMB_SOURCE {
            return None;
        }
        let mut buf = vec![0u8; size as usize];
        f.read(id, 0, &mut buf).ok()?;
        buf
    };
    let img = image::load_from_memory(&bytes).ok()?.thumbnail(320, 320).to_rgba8();
    Some(egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw()))
}

fn ext(name: &str) -> String {
    name.rsplit_once('.').map(|(_, e)| e.to_lowercase()).unwrap_or_default()
}

fn kind_icon(e: &Entry) -> Icon {
    if e.dir {
        Icon::Folder
    } else if IMAGE_EXTS.contains(&ext(&e.name).as_str()) {
        Icon::Picture
    } else {
        Icon::File
    }
}

fn icon_button(ui: &mut egui::Ui, icon: Icon, tip: &str, enabled: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(34.0), if enabled { Sense::click() } else { Sense::hover() });
    let hovered = enabled && resp.hovered();
    if hovered {
        ui.painter().rect(rect, 6, theme::HOVER, Stroke::new(1.0_f32, theme::GOLD), StrokeKind::Inside);
    }
    let color = if !enabled { theme::MUTED.gamma_multiply(0.45) } else if hovered { theme::GOLD_BRIGHT } else { theme::TEXT };
    icons::paint(ui.painter(), Rect::from_center_size(rect.center(), Vec2::splat(18.0)), icon, color);
    let resp = resp.on_hover_text(tip);
    if enabled {
        resp.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        resp
    }
}

fn theme_fit(p: &egui::Painter, name: &str, width: f32) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple(text::display(name).into_owned(), text::regular(13.0), theme::TEXT, width);
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    job.wrap.overflow_character = Some('…');
    p.layout_job(job)
}

fn title(ui: &mut egui::Ui, t: &str) {
    ui.label(RichText::new(t).font(text::semibold(17.0)).color(theme::GOLD));
    ui.add_space(6.0);
}

fn body(ui: &mut egui::Ui, t: &str) {
    ui.label(RichText::new(t).color(theme::TEXT));
}

fn buttons(ui: &mut egui::Ui, ok: &str, enabled: bool) -> (bool, bool) {
    let _ = enabled;
    buttons_labeled(ui, ok, "Cancel")
}

fn buttons_labeled(ui: &mut egui::Ui, ok: &str, cancel: &str) -> (bool, bool) {
    ui.add_space(12.0);
    let mut out = (false, false);
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        out.0 = theme::action_button(ui, vec2(150.0, 38.0), ok, Look::Primary, None, true).clicked();
        if !cancel.is_empty() {
            out.1 = theme::action_button(ui, vec2(110.0, 38.0), cancel, Look::Plain, None, true).clicked();
        }
    });
    out
}

pub fn size(n: u64) -> String {
    let units = ["B", "KB", "MB", "GB", "TB"];
    let (mut v, mut i) = (n as f64, 0);
    while v >= 1024.0 && i < units.len() - 1 {
        v /= 1024.0;
        i += 1;
    }
    if i == 0 || v >= 100.0 { format!("{v:.0} {}", units[i]) } else { format!("{v:.1} {}", units[i]) }
}

fn when(t: i64) -> String {
    // Local date and time, like Explorer: 2026-11-23 18:42.
    let secs = t + local_offset();
    let days = secs.div_euclid(86400);
    let rem = secs.rem_euclid(86400);
    let (y, m, d) = civil(days);
    format!("{y:04}-{m:02}-{d:02} {:02}:{:02}", rem / 3600, rem % 3600 / 60)
}

/// Days since 1970-01-01 → (year, month, day).
fn civil(days: i64) -> (i64, i64, i64) {
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

fn local_offset() -> i64 {
    use windows_sys::Win32::System::Time::{GetTimeZoneInformation, TIME_ZONE_INFORMATION};
    let mut tz: TIME_ZONE_INFORMATION = unsafe { std::mem::zeroed() };
    let state = unsafe { GetTimeZoneInformation(&mut tz) };
    let bias = tz.Bias + if state == 2 { tz.DaylightBias } else { tz.StandardBias };
    -(bias as i64) * 60
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_and_sizes_read_nicely() {
        assert_eq!(civil(0), (1970, 1, 1));
        assert_eq!(civil(20_780), (2026, 11, 23));
        assert_eq!(size(512), "512 B");
        assert_eq!(size(1536), "1.5 KB");
        assert_eq!(size(10 * GB), "10.0 GB");
    }
}
