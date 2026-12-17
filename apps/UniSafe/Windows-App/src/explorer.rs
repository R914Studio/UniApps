//! The open safe: an Explorer-style window with folders, list and thumbnail
//! views, adding (drag in, Add files, paste), moving (drag onto a folder or
//! a folder in the path), exporting, renaming, deleting,
//! and Settings (make the safe bigger). While it's open the safe is also a
//! drive letter (see drive.rs). Closing the window locks the safe.

use crate::fs::{Entry, Fs, FsError, Id, ROOT};
use crate::icons::{self, Icon};
use crate::theme::{self, Look};
use crate::transfer::{self, Job};
use crate::drive::Drive;
use crate::video::{self, VIDEO_EXTS};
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

#[derive(PartialEq, Clone, Copy, Debug)]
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
    /// Closing while files are open in other programs (with the state of
    /// "Don't show this again").
    StillOpen(usize, bool),
    /// Opening this many files at once (asks first).
    OpenMany(Vec<Id>),
    /// Items were dragged out and copied: keep them in the safe, or move them?
    DraggedOut(Vec<Id>),
}

/// Opening more files than this at once asks first.
const MANY_FILES: usize = 10;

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
    /// Asks for a thumbnail: images are read from the safe, videos from
    /// their path on the safe's drive.
    thumb_tx: Sender<(Id, Option<PathBuf>)>,
    thumb_rx: Receiver<(Id, Option<egui::ColorImage>)>,
    stop: Arc<AtomicBool>,
    /// Locking: `Some(done)` once closing has started.
    closing: Option<Arc<AtomicBool>>,
    /// The UniSafe logo, at the left of the toolbar.
    logo: egui::TextureHandle,
    /// The safe as a drive letter, while it's open.
    drive: Option<Drive>,
    drive_error: String,
    /// Close even though files are still open elsewhere.
    force_close: bool,
    /// Warn about files still open in other programs when closing (Settings).
    warn_open: bool,
    focus_dialog: bool,
    /// The items being dragged to another folder.
    dragging: Option<Vec<Id>>,
    /// Items dragged out of the safe, while Windows copies them.
    dropped: Option<crate::dragout::Dropped>,
    /// Moving out: remove these once Windows has finished copying them.
    moving_out: Option<(Vec<Id>, Instant, Option<Instant>)>,
    /// Ctrl+V was down in the last frame (so one press pastes once).
    ctrl_v_was_down: bool,
    /// The item the arrow keys move from (the last one clicked or reached).
    cursor: Option<Id>,
    /// Scroll the cursor's item into view in the next frame.
    scroll_to_cursor: bool,
    /// Where each item was drawn in the last frame.
    rects: Vec<(Id, Rect)>,
    /// Items per row in the thumbnail view (1 in the list).
    cols: usize,
    /// The folder under the pointer while dragging (found again each frame).
    drop_target: Option<(Id, String)>,
}

impl Explorer {
    pub fn new(fs: Fs, safe_path: PathBuf, ctx: &egui::Context, logo: egui::TextureHandle) -> Self {
        Self::build(fs, safe_path, ctx, logo, true)
    }

    fn build(fs: Fs, safe_path: PathBuf, ctx: &egui::Context, logo: egui::TextureHandle, mount: bool) -> Self {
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
        let (thumb_tx, rx) = channel::<(Id, Option<PathBuf>)>();
        let (tx, thumb_rx) = channel();
        {
            let (fs, ctx) = (fs.clone(), ctx.clone());
            std::thread::spawn(move || {
                let mut video_ready = None;
                while let Ok((id, path)) = rx.recv() {
                    let image = match path {
                        Some(path) => (*video_ready.get_or_insert_with(video::init)).then(|| video::frame(&path, 320)).flatten(),
                        None => thumbnail(&fs, id),
                    };
                    if tx.send((id, image)).is_err() {
                        return;
                    }
                    ctx.request_repaint();
                }
            });
        }
        let first_view = if fs.lock().unwrap().view(ROOT) == Some(true) { View::Grid } else { View::List };
        let (drive, drive_error) = match mount.then(|| Drive::mount(fs.clone())) {
            Some(Ok(d)) => (Some(d), String::new()),
            Some(Err(e)) => (None, e),
            None => (None, "No drive in tests.".to_string()),
        };
        Explorer {
            logo,
            drive,
            drive_error,
            force_close: false,
            warn_open: !crate::settings::Settings::load().skip_open_files_warning,
            fs,
            safe_path,
            dir: ROOT,
            entries: Vec::new(),
            refresh: true,
            refreshed: Instant::now(),
            selected: BTreeSet::new(),
            anchor: None,
            view: first_view,
            dialog: None,
            job: None,
            thumbs: HashMap::new(),
            thumb_tx,
            thumb_rx,
            stop,
            closing: None,
            focus_dialog: false,
            dragging: None,
            dropped: None,
            moving_out: None,
            drop_target: None,
            ctrl_v_was_down: false,
            cursor: None,
            scroll_to_cursor: false,
            rects: Vec::new(),
            cols: 1,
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
        if open > 0 && !self.force_close && self.warn_open {
            self.dialog = Some(Dialog::StillOpen(open, false));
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
        self.cursor = None;
        self.refresh = true;
        // Each folder opens the way it was last shown (list or thumbnails).
        if let Some(thumbnails) = self.fs.lock().unwrap().view(dir) {
            self.view = if thumbnails { View::Grid } else { View::List };
        }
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
        let ctrl_v_now = ctx.input(|i| i.focused) && clipboard::ctrl_v_down();
        let ctrl_v = ctrl_v_now && !self.ctrl_v_was_down;
        self.ctrl_v_was_down = ctrl_v_now;
        if self.dialog.is_none() && self.job.is_none() && !ctx.wants_keyboard_input() {
            self.shortcuts(ctx, ctrl_v);
        }

        self.finish_moving_out(ctx);
        self.drop_target = None;
        self.rects.clear();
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
        self.scroll_to_cursor = false;
        self.finish_drag(ctx);
        self.dialogs(ctx);
        self.job_window(ctx);
    }

    // ---------- Moving by dragging ----------

    /// Starts dragging from `id`: the selection if `id` is in it, else just `id`.
    fn start_drag(&mut self, id: Id) {
        if !self.selected.contains(&id) {
            self.selected = [id].into();
            self.anchor = Some(id);
        }
        self.dragging = Some(self.selected.iter().copied().collect());
    }

    /// While dragging: is the pointer over `rect`, a drop place for folder
    /// `id`? Remembers it as the target and returns true (to highlight it).
    fn drop_spot(&mut self, ui: &egui::Ui, rect: Rect, id: Id, name: &str) -> bool {
        let Some(moving) = &self.dragging else { return false };
        if moving.contains(&id) {
            return false;
        }
        let over = ui.ctx().pointer_hover_pos().is_some_and(|p| rect.contains(p) && ui.clip_rect().contains(p));
        if over {
            self.drop_target = Some((id, name.to_string()));
        }
        over
    }

    /// Draws what's being dragged next to the pointer, and moves it when the
    /// mouse button is let go over a folder.
    fn finish_drag(&mut self, ctx: &egui::Context) {
        let Some(moving) = &self.dragging else { return };
        let (released, pos) = ctx.input(|i| (!i.pointer.primary_down(), i.pointer.latest_pos()));
        if released {
            let moving = self.dragging.take().unwrap_or_default();
            if let Some((dest, _)) = self.drop_target.take() {
                self.move_into(moving, dest);
            }
            return;
        }
        if pos.is_some_and(|p| !ctx.screen_rect().shrink(2.0).contains(p)) {
            let moving = self.dragging.take().unwrap_or_default();
            self.drop_target = None;
            self.drag_out(moving);
            return;
        }
        ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
        let Some(pos) = pos else { return };
        let first = moving.first().and_then(|id| self.entries.iter().find(|e| e.id == *id));
        let (what, icon) = match (moving.len(), first) {
            (1, Some(e)) => (text::display(&e.name).into_owned(), kind_icon(e)),
            (n, _) => (format!("{n} items"), Icon::File),
        };
        let target = self.drop_target.as_ref().map(|(id, name)| if *id == ROOT { "Safe".to_string() } else { text::display(name).into_owned() });
        egui::Area::new(egui::Id::new("drag_ghost"))
            .order(egui::Order::Tooltip)
            .fixed_pos(pos + vec2(16.0, 14.0))
            .interactable(false)
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(theme::RAISED)
                    .stroke(Stroke::new(1.0_f32, if target.is_some() { theme::GOLD } else { theme::BORDER }))
                    .corner_radius(8)
                    .inner_margin(egui::Margin::symmetric(10, 7))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let (r, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                            icons::paint(ui.painter(), r, icon, theme::GOLD);
                            ui.label(RichText::new(what).font(text::semibold(13.0)).color(theme::TEXT));
                        });
                        if let Some(t) = target {
                            ui.label(RichText::new(format!("Move to {t}")).font(text::regular(12.5)).color(theme::GOLD_BRIGHT));
                        }
                    });
            });
    }

    /// The items left the window: a Windows drag takes over, so they can be
    /// dropped on the desktop or in a folder (Windows copies them from the
    /// safe's drive). Then: keep them in the safe, or move them out?
    fn drag_out(&mut self, ids: Vec<Id>) {
        if self.job.is_some() || self.moving_out.is_some() {
            return;
        }
        let paths: Vec<PathBuf> = ids.iter().filter_map(|&id| self.drive_path(id)).collect();
        if paths.is_empty() {
            self.dialog = Some(Dialog::Message(format!("Dragging out needs the safe's drive: {} Use Export instead.", self.drive_error)));
            return;
        }
        match crate::dragout::drag_out(&paths) {
            Ok(Some(dropped)) => {
                self.dropped = Some(dropped);
                self.dialog = Some(Dialog::DraggedOut(ids));
            }
            Ok(None) => {}
            Err(e) => self.dialog = Some(Dialog::Message(format!("Couldn't drag the files out: {e}"))),
        }
    }

    /// Moving out: once Windows has finished copying (nothing of the safe
    /// still open), the originals are removed from the safe.
    fn finish_moving_out(&mut self, ctx: &egui::Context) {
        let Some((ids, since, quiet)) = &mut self.moving_out else { return };
        let copying = self.dropped.as_ref().is_some_and(|d| d.copying());
        let open = self.drive.as_ref().map_or(0, |d| d.open_files());
        let busy = copying || open > 0 || since.elapsed() < Duration::from_millis(800);
        if busy {
            *quiet = None;
        } else if quiet.is_none() {
            *quiet = Some(Instant::now());
        }
        // Quiet for a whole second: the copy is done.
        if quiet.is_some_and(|q| q.elapsed() >= Duration::from_secs(1)) {
            let ids = std::mem::take(ids);
            self.moving_out = None;
            self.dropped = None;
            let result = {
                let mut f = self.fs.lock().unwrap();
                ids.iter().try_for_each(|&id| f.remove_all(id))
            };
            self.thumbs.retain(|id, _| !ids.contains(id));
            self.selected.clear();
            self.run(result);
        } else {
            ctx.request_repaint_after(Duration::from_millis(250));
        }
    }

    /// Moves `ids` into folder `dest`, keeping their names.
    fn move_into(&mut self, ids: Vec<Id>, dest: Id) {
        let mut problems = Vec::new();
        {
            let mut f = self.fs.lock().unwrap();
            for id in ids {
                let Ok(node) = f.node(id) else { continue };
                if node.parent == dest {
                    continue;
                }
                let name = node.name.clone();
                if let Err(e) = f.rename(id, dest, &name, false) {
                    let why = match e {
                        FsError::Exists => "that folder already has something with the same name.".to_string(),
                        FsError::BadName => "a folder can't go inside itself.".to_string(),
                        e => e.to_string(),
                    };
                    problems.push(format!("\"{}\" wasn't moved: {why}", text::display(&name)));
                }
            }
        }
        self.selected.clear();
        self.run(Ok(()));
        if !problems.is_empty() {
            self.dialog = Some(Dialog::Message(problems.join("\n")));
        }
    }

    fn shortcuts(&mut self, ctx: &egui::Context, ctrl_v: bool) {
        let (del, f2, back, enter, all, paste, ctrl) = ctx.input(|i| {
            (
                i.key_pressed(egui::Key::Delete),
                i.key_pressed(egui::Key::F2),
                i.key_pressed(egui::Key::Backspace),
                i.key_pressed(egui::Key::Enter),
                i.modifiers.command && i.key_pressed(egui::Key::A),
                ctrl_v || i.events.iter().any(|e| matches!(e, egui::Event::Paste(_))),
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
        if enter && !self.selected.is_empty() {
            self.open_selected();
        }
        self.arrow_keys(ctx);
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

    /// Opens the selection: one folder goes into it; files (any number)
    /// each open in their usual program. Many at once asks first.
    fn open_selected(&mut self) {
        let ids: Vec<Id> = self.selected.iter().copied().collect();
        if let [one] = ids.as_slice() {
            self.open(*one);
            return;
        }
        let files: Vec<Id> = {
            let f = self.fs.lock().unwrap();
            ids.into_iter().filter(|&id| f.node(id).is_ok_and(|n| !n.dir)).collect()
        };
        if files.len() > MANY_FILES {
            self.dialog = Some(Dialog::OpenMany(files));
        } else {
            for id in files {
                self.open(id);
            }
        }
    }

    /// Arrow keys, Home / End and Page Up / Down move through the items:
    /// alone they select the item reached, with Shift they select from the
    /// anchor to it, with Ctrl they only move (Ctrl+Space then adds or
    /// removes it).
    fn arrow_keys(&mut self, ctx: &egui::Context) {
        let n = self.entries.len();
        if n == 0 {
            return;
        }
        let cols = if self.view == View::Grid { self.cols.max(1) } else { 1 } as isize;
        let page = (10 / cols).max(1) * cols;
        let (step, to, m, space) = ctx.input(|i| {
            let k = |key| i.key_pressed(key);
            let step = if k(egui::Key::ArrowUp) {
                Some(-cols)
            } else if k(egui::Key::ArrowDown) {
                Some(cols)
            } else if k(egui::Key::ArrowLeft) && cols > 1 {
                Some(-1)
            } else if k(egui::Key::ArrowRight) && cols > 1 {
                Some(1)
            } else if k(egui::Key::PageUp) {
                Some(-page)
            } else if k(egui::Key::PageDown) {
                Some(page)
            } else {
                None
            };
            let to = if k(egui::Key::Home) { Some(0) } else if k(egui::Key::End) { Some(n - 1) } else { None };
            (step, to, i.modifiers, k(egui::Key::Space))
        });
        let here = self.cursor.and_then(|c| self.entries.iter().position(|e| e.id == c));
        if space && m.command {
            if let Some(i) = here {
                let id = self.entries[i].id;
                if !self.selected.remove(&id) {
                    self.selected.insert(id);
                }
                self.anchor = Some(id);
            }
            return;
        }
        let next = match (to, step, here) {
            (Some(t), _, _) => t,
            (None, Some(_), None) => 0,
            (None, Some(d), Some(i)) => (i as isize + d).clamp(0, n as isize - 1) as usize,
            (None, None, _) => return,
        };
        let id = self.entries[next].id;
        self.cursor = Some(id);
        self.scroll_to_cursor = true;
        if m.shift {
            let a = self.anchor.and_then(|a| self.entries.iter().position(|e| e.id == a)).unwrap_or(next);
            self.selected = self.entries[a.min(next)..=a.max(next)].iter().map(|e| e.id).collect();
        } else if !m.command {
            self.selected = [id].into();
            self.anchor = Some(id);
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
                    let size = self.logo.size_vec2() * (28.0 / self.logo.size_vec2().y);
                    ui.add(egui::Image::new((self.logo.id(), size)));
                    ui.add_space(14.0);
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
                            self.fs.lock().unwrap().set_view(self.dir, next == View::Grid);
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
            if i != last && self.drop_spot(ui, label.rect.expand(4.0), id, &name) {
                ui.painter().rect_stroke(label.rect.expand2(vec2(6.0, 4.0)), 6, Stroke::new(1.5_f32, theme::GOLD), StrokeKind::Outside);
            }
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
                    if self.moving_out.is_some() {
                        ui.label(RichText::new("Moving out: waiting for Windows to finish copying…").color(theme::GOLD_BRIGHT).size(13.0));
                    }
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
            self.cursor = Some(id);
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
            self.cursor = Some(id);
        }
        if resp.double_clicked() {
            self.open_selected();
        }
    }

    fn item_menu(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        if ui.button("Open").clicked() {
            self.open_selected();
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

    /// The whole file area, registered before the files so they sit on top:
    /// a click on any empty spot clears the selection, a right-click there
    /// opens the New folder / Paste menu.
    fn background_area(ui: &mut egui::Ui) -> egui::Response {
        ui.interact(ui.max_rect(), ui.id().with("background"), Sense::click())
    }

    /// Notes where an item was drawn, and scrolls to it if the arrow keys
    /// just moved there.
    fn placed(&mut self, ui: &egui::Ui, id: Id, rect: Rect) {
        self.rects.push((id, rect));
        if self.scroll_to_cursor && self.cursor == Some(id) {
            ui.scroll_to_rect(rect, None);
        }
    }

    fn background(&mut self, bg: egui::Response, ctx: &egui::Context) {
        if bg.clicked() {
            self.selected.clear();
        }
        bg.context_menu(|ui| self.background_menu(ui, ctx));
    }

    fn list_view(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let bg = Self::background_area(ui);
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
                let (rect, resp) = ui.allocate_exact_size(vec2(w, ROW), Sense::click_and_drag());
                if resp.drag_started() {
                    self.start_drag(e.id);
                }
                let target = e.dir && self.drop_spot(ui, rect, e.id, &e.name);
                self.placed(ui, e.id, rect);
                let selected = self.selected.contains(&e.id);
                let p = ui.painter();
                if target {
                    p.rect(rect.shrink2(vec2(0.0, 1.0)), 6, theme::HOVER, Stroke::new(2.0_f32, theme::GOLD_BRIGHT), StrokeKind::Inside);
                } else if selected {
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
                if self.cursor == Some(e.id) && !selected {
                    p.rect_stroke(rect.shrink2(vec2(0.0, 1.0)), 6, Stroke::new(1.0_f32, theme::GOLD_DEEP), StrokeKind::Inside);
                }
                self.click(e.id, &resp, ui);
                resp.context_menu(|ui| self.item_menu(ui, ctx));
            }
        });
        self.background(bg, ctx);
    }

    fn grid_view(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let bg = Self::background_area(ui);
        let w = ui.available_width();
        let cols = ((w + 12.0) / (TILE + 12.0)).floor().max(1.0) as usize;
        self.cols = cols;
        let entries = self.entries.clone();
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            for row in entries.chunks(cols) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;
                    for e in row {
                        let (rect, resp) = ui.allocate_exact_size(vec2(TILE, TILE + 34.0), Sense::click_and_drag());
                        if resp.drag_started() {
                            self.start_drag(e.id);
                        }
                        let target = e.dir && self.drop_spot(ui, rect, e.id, &e.name);
                        self.placed(ui, e.id, rect);
                        let selected = self.selected.contains(&e.id);
                        let p = ui.painter().clone();
                        let (fill, line) = if target { (theme::HOVER, theme::GOLD_BRIGHT) } else if selected { (theme::RAISED, theme::GOLD) } else if resp.hovered() { (theme::HOVER, Color32::TRANSPARENT) } else { (theme::SURFACE, Color32::TRANSPARENT) };
                        p.rect(rect, 10, fill, Stroke::new(1.5_f32, line), StrokeKind::Inside);
                        let pic = Rect::from_min_size(rect.min + vec2(8.0, 8.0), Vec2::splat(TILE - 16.0));
                        let is_image = !e.dir && e.size <= MAX_THUMB_SOURCE && IMAGE_EXTS.contains(&ext(&e.name).as_str());
                        let is_video = !e.dir && e.size > 0 && VIDEO_EXTS.contains(&ext(&e.name).as_str());
                        match self.thumbs.get(&e.id) {
                            Some(Some(tex)) => {
                                theme::image_cover(&p, pic, tex, egui::CornerRadius::same(6));
                                if is_video {
                                    play_badge(&p, pic);
                                }
                            }
                            Some(None) | None => {
                                if !self.thumbs.contains_key(&e.id) {
                                    // Videos are read through the drive; without one they keep the icon.
                                    let request = if is_image { Some(None) } else if is_video { self.drive_path(e.id).map(Some) } else { None };
                                    if let Some(path) = request {
                                        self.thumbs.insert(e.id, None);
                                        let _ = self.thumb_tx.send((e.id, path));
                                    }
                                }
                                let color = if e.dir { theme::GOLD } else { theme::MUTED };
                                icons::paint(&p, Rect::from_center_size(pic.center(), Vec2::splat(48.0)), kind_icon(e), color);
                            }
                        }
                        let name = theme_fit(&p, &e.name, TILE - 14.0);
                        p.galley(pos2(rect.left() + 7.0, pic.bottom() + 8.0), name, theme::TEXT);
                        if self.cursor == Some(e.id) && !selected {
                            p.rect_stroke(rect, 10, Stroke::new(1.0_f32, theme::GOLD_DEEP), StrokeKind::Inside);
                        }
                        self.click(e.id, &resp, ui);
                        resp.context_menu(|ui| self.item_menu(ui, ctx));
                    }
                });
                ui.add_space(12.0);
            }
        });
        self.background(bg, ctx);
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
                    ui.add_space(10.0);
                    ui.label(RichText::new("When closing").font(text::semibold(14.0)).color(theme::TEXT));
                    if ui.checkbox(&mut self.warn_open, "Warn me if files from the safe are still open in other programs").changed() {
                        let mut s = crate::settings::Settings::load();
                        s.skip_open_files_warning = !self.warn_open;
                        s.save();
                    }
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
                Dialog::StillOpen(n, never) => {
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
                    ui.add_space(6.0);
                    ui.checkbox(never, "Don't show this again")
                        .on_hover_text("You can turn this warning back on in Settings.");
                    let (ok, cancel) = buttons_labeled(ui, "Lock anyway", "Cancel");
                    if *never && (ok || cancel) {
                        action = Some(Box::new(|ex: &mut Explorer, _| {
                            ex.warn_open = false;
                            let mut s = crate::settings::Settings::load();
                            s.skip_open_files_warning = true;
                            s.save();
                        }));
                    }
                    if ok {
                        let before = action.take();
                        action = Some(Box::new(move |ex: &mut Explorer, ctx| {
                            if let Some(a) = before {
                                a(ex, ctx);
                            }
                            ex.force_close = true;
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }));
                        close = true;
                    }
                    close |= cancel;
                }
                Dialog::DraggedOut(ids) => {
                    let n = ids.len();
                    title(ui, &format!("Keep {} in the safe?", if n == 1 { "the original" } else { "the originals" }));
                    body(ui, &format!(
                        "{} copied out of the safe. Keep {} in the safe as well (a copy), or remove {} from the safe (a move)?",
                        if n == 1 { "1 item was".to_string() } else { format!("{n} items were") },
                        if n == 1 { "it" } else { "them" },
                        if n == 1 { "it" } else { "them" },
                    ));
                    let (keep, remove) = buttons_labeled(ui, "Keep in the safe", "Remove from the safe");
                    if remove {
                        let ids = ids.clone();
                        action = Some(Box::new(move |ex: &mut Explorer, _| {
                            ex.moving_out = Some((ids, Instant::now(), None));
                        }));
                    }
                    if keep {
                        self.dropped = None;
                    }
                    close |= keep || remove;
                }
                Dialog::OpenMany(ids) => {
                    title(ui, &format!("Open {} files?", ids.len()));
                    body(ui, "Each one opens in its own window.");
                    let (ok, cancel) = buttons(ui, "Open all", true);
                    if ok {
                        let ids = ids.clone();
                        action = Some(Box::new(move |ex: &mut Explorer, _| {
                            for id in ids {
                                ex.open(id);
                            }
                        }));
                    }
                    close |= ok || cancel;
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

/// A round play button in the middle of a video's thumbnail.
fn play_badge(p: &egui::Painter, pic: Rect) {
    let c = pic.center();
    p.circle_filled(c, 17.0, Color32::from_black_alpha(150));
    let r = 7.5;
    p.add(egui::Shape::convex_polygon(
        vec![pos2(c.x - r * 0.6, c.y - r), pos2(c.x + r, c.y), pos2(c.x - r * 0.6, c.y + r)],
        Color32::WHITE,
        Stroke::NONE,
    ));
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
        // Wide enough for the label.
        let width = |label: &str, min: f32| (label.chars().count() as f32 * 8.5 + 36.0).max(min);
        out.0 = theme::action_button(ui, vec2(width(ok, 150.0), 38.0), ok, Look::Primary, None, true).clicked();
        if !cancel.is_empty() {
            out.1 = theme::action_button(ui, vec2(width(cancel, 110.0), 38.0), cancel, Look::Plain, None, true).clicked();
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

/// The file view driven like a person would: clicks with Ctrl and Shift,
/// and the arrow keys (in a window with no drive letter).
#[cfg(test)]
mod ui_tests {
    use super::*;
    use crate::container::BLOCK;
    use crate::crypto::KdfCost;
    use crate::safe::{self, Opened};
    use egui::{Event, Key, Modifiers, PointerButton, RawInput};

    struct Harness {
        ctx: egui::Context,
        ex: Explorer,
        time: f64,
        _dir: tempfile::TempDir,
    }

    impl Harness {
        fn new(names: &[&str]) -> Self {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("t.safe");
            safe::create(&path, [64 * BLOCK as u64, 8 * BLOCK as u64], ["one", "two", "wipe"], KdfCost::TEST, &mut |_| {}).unwrap();
            let Ok(Opened::Safe(mut fs)) = safe::open(&path, "one", KdfCost::TEST, &mut |_| {}) else { panic!("open") };
            for n in names {
                fs.create_file(ROOT, n).unwrap();
            }
            let ctx = egui::Context::default();
            theme::apply(&ctx);
            let logo = ctx.load_texture("logo", egui::ColorImage::new([4, 4], Color32::WHITE), Default::default());
            let mut ex = Explorer::build(fs, path, &ctx, logo, false);
            ex.view = View::List;
            let mut h = Harness { ctx, ex, time: 0.0, _dir: dir };
            h.frame(vec![], Modifiers::NONE);
            h.frame(vec![], Modifiers::NONE);
            h
        }

        fn frame(&mut self, events: Vec<Event>, modifiers: Modifiers) {
            self.time += 0.05;
            let raw = RawInput {
                screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(960.0, 600.0))),
                time: Some(self.time),
                modifiers,
                events,
                ..Default::default()
            };
            let ex = &mut self.ex;
            let _ = self.ctx.run(raw, |ctx| ex.show(ctx));
        }

        fn click(&mut self, name: &str, m: Modifiers) {
            let id = self.id(name);
            let pos = self.ex.rects.iter().find(|(i, _)| *i == id).expect("drawn").1.center();
            let button = |pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: m };
            // A pause first, so two clicks never count as a double-click.
            self.time += 1.0;
            self.frame(vec![Event::PointerMoved(pos)], m);
            self.frame(vec![button(true)], m);
            self.frame(vec![button(false)], m);
        }

        fn key(&mut self, key: Key, m: Modifiers) {
            let ev = |pressed| Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: m };
            self.frame(vec![ev(true)], m);
            self.frame(vec![ev(false)], m);
        }

        fn id(&self, name: &str) -> Id {
            self.ex.entries.iter().find(|e| e.name == name).unwrap().id
        }

        fn selected(&self) -> Vec<String> {
            let mut v: Vec<String> = self.ex.entries.iter().filter(|e| self.ex.selected.contains(&e.id)).map(|e| e.name.clone()).collect();
            v.sort();
            v
        }
    }

    /// Ctrl as the window library reports it on Windows.
    const CTRL: Modifiers = Modifiers { ctrl: true, command: true, ..Modifiers::NONE };

    const FILES: [&str; 5] = ["a.txt", "b.txt", "c.txt", "d.txt", "e.txt"];

    #[test]
    fn ctrl_and_shift_clicks_select_several() {
        let mut h = Harness::new(&FILES);
        h.click("b.txt", Modifiers::NONE);
        assert_eq!(h.selected(), ["b.txt"]);
        h.click("d.txt", CTRL);
        assert_eq!(h.selected(), ["b.txt", "d.txt"]);
        h.click("b.txt", CTRL);
        assert_eq!(h.selected(), ["d.txt"]);
        // Shift selects from the last item clicked (b, as in Explorer).
        h.click("e.txt", Modifiers::SHIFT);
        assert_eq!(h.selected(), ["b.txt", "c.txt", "d.txt", "e.txt"]);
        h.click("a.txt", Modifiers::NONE);
        h.click("c.txt", Modifiers::SHIFT);
        assert_eq!(h.selected(), ["a.txt", "b.txt", "c.txt"]);
    }

    #[test]
    fn arrow_keys_move_and_shift_extends() {
        let mut h = Harness::new(&FILES);
        h.key(Key::ArrowDown, Modifiers::NONE);
        assert_eq!(h.selected(), ["a.txt"]);
        h.key(Key::ArrowDown, Modifiers::NONE);
        assert_eq!(h.selected(), ["b.txt"]);
        h.key(Key::ArrowDown, Modifiers::SHIFT);
        h.key(Key::ArrowDown, Modifiers::SHIFT);
        assert_eq!(h.selected(), ["b.txt", "c.txt", "d.txt"]);
        h.key(Key::ArrowUp, Modifiers::NONE);
        assert_eq!(h.selected(), ["c.txt"]);
        h.key(Key::End, Modifiers::NONE);
        assert_eq!(h.selected(), ["e.txt"]);
        h.key(Key::Home, Modifiers::SHIFT);
        assert_eq!(h.selected().len(), 5);
    }

    #[test]
    fn ctrl_arrows_move_without_selecting_and_ctrl_space_adds() {
        let mut h = Harness::new(&FILES);
        h.click("a.txt", Modifiers::NONE);
        h.key(Key::ArrowDown, CTRL);
        h.key(Key::ArrowDown, CTRL);
        assert_eq!(h.selected(), ["a.txt"]);
        h.key(Key::Space, CTRL);
        assert_eq!(h.selected(), ["a.txt", "c.txt"]);
    }

    /// Right-clicks a point and reports whether a menu is open afterwards.
    fn right_click_opens_menu(h: &mut Harness, pos: egui::Pos2) -> bool {
        let button = |pressed| Event::PointerButton { pos, button: PointerButton::Secondary, pressed, modifiers: Modifiers::NONE };
        h.time += 1.0;
        h.frame(vec![Event::PointerMoved(pos)], Modifiers::NONE);
        h.frame(vec![button(true)], Modifiers::NONE);
        h.frame(vec![button(false)], Modifiers::NONE);
        h.frame(vec![], Modifiers::NONE);
        h.ctx.memory(|m| m.layer_ids().any(|l| l.order == egui::Order::Foreground && m.areas().is_visible(&l)))
    }

    #[test]
    fn right_click_on_empty_space_opens_the_menu() {
        for view in [View::List, View::Grid] {
            let mut h = Harness::new(&FILES);
            h.ex.view = view;
            h.frame(vec![], Modifiers::NONE);
            h.frame(vec![], Modifiers::NONE);
            assert!(right_click_opens_menu(&mut h, pos2(700.0, 500.0)), "{view:?}: no menu on empty space");
        }
        let mut h = Harness::new(&[]);
        assert!(right_click_opens_menu(&mut h, pos2(480.0, 400.0)), "empty folder: no menu");
        let mut h = Harness::new(&FILES);
        assert!(!right_click_opens_menu(&mut h, pos2(900.0, 25.0)), "probe sees a menu where there is none");
    }
}
