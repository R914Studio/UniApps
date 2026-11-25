//! The viewer window: navigation, zoom & pan, the square button bar, overlays.

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::Arc,
    sync::mpsc::{Receiver, channel},
    time::Duration,
};

use eframe::egui::{
    self, Align2, Color32, ColorImage, CursorIcon, Event, FontId, Id, Key, Mesh, MouseWheelUnit,
    PointerButton, Pos2, Rect, Sense, Stroke, StrokeKind, TextureFilter, TextureHandle,
    TextureOptions, TextureWrapMode, Vec2, ViewportCommand, pos2, vec2,
};

use crate::{
    decode::Decoded,
    edit,
    editor::{self, Editor},
    icons::{self, Icon},
    library::{self, file_name},
    loader::Loader,
    settings::Settings,
    theme,
};

/// Seconds without mouse movement before the controls fade out.
const IDLE_HIDE_SECS: f64 = 2.0;
/// Fraction of the window width on each side that acts as a Prev/Next click zone.
const EDGE_ZONE: f32 = 0.18;
const BUTTON: f32 = 40.0;
const BUTTON_GAP: f32 = 6.0;

const LINEAR: TextureOptions = TextureOptions {
    magnification: TextureFilter::Linear,
    minification: TextureFilter::Linear,
    wrap_mode: TextureWrapMode::ClampToEdge,
    mipmap_mode: None,
};
const NEAREST: TextureOptions = TextureOptions {
    magnification: TextureFilter::Nearest,
    minification: TextureFilter::Linear,
    wrap_mode: TextureWrapMode::ClampToEdge,
    mipmap_mode: None,
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum ZoomMode {
    /// Fit large images, show small ones at 100%.
    Auto,
    Fit,
    Fill,
    Actual,
    /// The user zoomed manually.
    Custom,
}

#[derive(Clone, Copy, PartialEq)]
enum Action {
    Next,
    Prev,
    First,
    Last,
    Zoom(ZoomMode),
    ToggleFitActual(Option<Pos2>),
    ZoomBy(f32, Option<Pos2>),
    RotateCw,
    RotateCcw,
    Flip,
    ToggleInfo,
    ToggleHelp,
    ToggleFullscreen,
    Escape,
    OpenDialog,
    ShowInExplorer,
    CopyPath,
    Delete,
    ConfirmDelete,
    CancelDelete,
    UndoDelete,
    SetConfirmDelete(bool),
    /// Open or close the edit panel.
    ToggleEdit,
    Save,
    SaveAs,
    Redo,
    /// Yes / No in the open question (replace the file, lose the edits).
    ConfirmYes,
    ConfirmNo,
}

/// Something that would lose the edits, waiting for an answer.
enum Leave {
    Act(Action),
    Open(PathBuf),
    /// Closing the window.
    Quit,
}

/// A question shown in the middle of the window.
enum Confirm {
    /// Save over the original file.
    Overwrite,
    /// Going elsewhere drops the edits.
    Discard(Leave),
}

struct View {
    mode: ZoomMode,
    /// Points per original image pixel.
    scale: f32,
    /// Offset of the image centre from the viewport centre, in points.
    pan: Vec2,
    /// Quarter turns clockwise.
    rotation: u8,
    flip: bool,
}

impl View {
    fn new(mode: ZoomMode) -> Self {
        Self { mode, scale: 1.0, pan: Vec2::ZERO, rotation: 0, flip: false }
    }
}

enum Entry {
    Ready { data: Arc<Decoded>, textures: Vec<Option<TextureHandle>>, nearest: Option<TextureHandle> },
    Failed(String),
}

pub struct UniView {
    files: Vec<PathBuf>,
    index: usize,
    cache: HashMap<PathBuf, Entry>,
    loader: Loader,
    view: View,
    /// Last image actually drawn; kept on screen while the next one decodes.
    shown: Option<PathBuf>,

    show_info: bool,
    show_help: bool,
    last_activity: f64,
    title: String,
    max_side_set: bool,
    pending_open: Option<PathBuf>,

    checker: TextureHandle,
    logo: TextureHandle,

    settings: Settings,
    /// File waiting for the user to confirm deletion.
    delete_prompt: Option<PathBuf>,
    /// Most recently deleted file, for Ctrl+Z.
    last_deleted: Option<PathBuf>,
    /// Short message at the bottom of the window, and when it was shown.
    toast: Option<(String, f64)>,
    /// The edit panel is open (it edits whatever image is shown).
    edit_mode: bool,
    editor: Option<Editor>,
    confirm: Option<Confirm>,
    /// A save running in the background: (file written, result).
    saving: Option<Receiver<(PathBuf, Result<(), String>)>>,
    /// The user agreed to lose the edits: let the window close.
    quitting: bool,
}

impl UniView {
    pub fn new(cc: &eframe::CreationContext<'_>, start: Option<PathBuf>) -> Self {
        let ctx = &cc.egui_ctx;
        theme::apply(ctx);

        let (a, b) = (Color32::from_gray(0x2C), Color32::from_gray(0x3A));
        let checker = ctx.load_texture(
            "checker",
            ColorImage::new([2, 2], vec![a, b, b, a]),
            TextureOptions {
                magnification: TextureFilter::Nearest,
                minification: TextureFilter::Nearest,
                wrap_mode: TextureWrapMode::Repeat,
                mipmap_mode: None,
            },
        );
        let logo = ctx.load_texture("logo", render_logo(256), LINEAR);

        Self {
            files: Vec::new(),
            index: 0,
            cache: HashMap::new(),
            loader: Loader::new(ctx.clone()),
            view: View::new(ZoomMode::Auto),
            shown: None,
            show_info: true,
            show_help: false,
            last_activity: 0.0,
            title: String::new(),
            max_side_set: false,
            pending_open: start,
            checker,
            logo,
            settings: Settings::load(),
            delete_prompt: None,
            last_deleted: None,
            toast: None,
            edit_mode: false,
            editor: None,
            confirm: None,
            saving: None,
            quitting: false,
        }
    }

    // ---------------------------------------------------------------- files

    fn current(&self) -> Option<&PathBuf> {
        self.files.get(self.index)
    }

    fn open(&mut self, path: PathBuf) {
        let path = std::path::absolute(&path).unwrap_or(path);
        if path.is_dir() {
            self.files = library::scan_dir(&path);
            self.index = 0;
        } else {
            let dir = path.parent().map(Path::to_path_buf).unwrap_or_default();
            self.files = library::scan_dir(&dir);
            self.index = match self.files.iter().position(|p| p == &path) {
                Some(i) => i,
                None => {
                    // Unknown extension or odd path: still try to show it.
                    self.files.push(path);
                    self.files.len() - 1
                }
            };
        }
        self.view = View::new(ZoomMode::Auto);
        self.shown = None;
        self.update_wanted();
    }

    fn go_to(&mut self, index: usize) {
        if self.files.is_empty() || index == self.index {
            return;
        }
        self.index = index;
        // Keep a chosen fit mode across images; manual zoom goes back to Auto.
        let mode = if self.view.mode == ZoomMode::Custom { ZoomMode::Auto } else { self.view.mode };
        self.view = View::new(mode);
        self.update_wanted();
    }

    fn step(&mut self, delta: isize) {
        let n = self.files.len() as isize;
        if n > 0 {
            self.go_to((self.index as isize + delta).rem_euclid(n) as usize);
        }
    }

    /// The current image and its neighbours, in decode-priority order.
    fn window(&self) -> Vec<PathBuf> {
        let n = self.files.len() as isize;
        let mut out: Vec<PathBuf> = Vec::new();
        for d in [0, 1, -1, 2] {
            if n == 0 {
                break;
            }
            let p = &self.files[(self.index as isize + d).rem_euclid(n) as usize];
            if !out.contains(p) {
                out.push(p.clone());
            }
        }
        out
    }

    fn update_wanted(&mut self) {
        let window = self.window();
        let shown = self.shown.clone();
        self.cache.retain(|p, _| window.contains(p) || Some(p) == shown.as_ref());
        // Only the current image and its direct neighbours keep GPU textures.
        let keep_gpu: Vec<PathBuf> = window.iter().take(3).cloned().collect();
        for (p, e) in &mut self.cache {
            if let Entry::Ready { textures, nearest, .. } = e
                && !keep_gpu.contains(p)
                && Some(p) != shown.as_ref()
            {
                textures.iter_mut().for_each(|t| *t = None);
                *nearest = None;
            }
        }
        let wanted = window.into_iter().filter(|p| !self.cache.contains_key(p)).collect();
        self.loader.set_wanted(wanted);
    }

    fn receive(&mut self) {
        let mut got = false;
        while let Some((path, result)) = self.loader.try_recv() {
            if !self.window().contains(&path) {
                continue;
            }
            let entry = match result {
                Ok(data) => {
                    let n = data.levels.len();
                    Entry::Ready { data, textures: vec![None; n], nearest: None }
                }
                Err(e) => Entry::Failed(e),
            };
            self.cache.insert(path, entry);
            got = true;
        }
        if got {
            self.update_wanted();
        }
    }

    // ---------------------------------------------------------------- zoom

    fn image_size(&self, path: &Path) -> Option<Vec2> {
        match self.cache.get(path)? {
            Entry::Ready { data, .. } => {
                let [w, h] = data.orig_size;
                Some(if self.view.rotation % 2 == 1 { vec2(h as f32, w as f32) } else { vec2(w as f32, h as f32) })
            }
            Entry::Failed(_) => None,
        }
    }

    fn mode_scale(mode: ZoomMode, img: Vec2, viewport: Rect, ppp: f32) -> Option<f32> {
        let fit = (viewport.width() / img.x).min(viewport.height() / img.y);
        let actual = 1.0 / ppp;
        Some(match mode {
            ZoomMode::Auto => fit.min(actual),
            ZoomMode::Fit => fit,
            ZoomMode::Fill => (viewport.width() / img.x).max(viewport.height() / img.y),
            ZoomMode::Actual => actual,
            ZoomMode::Custom => return None,
        })
    }

    fn zoom_to(&mut self, new_scale: f32, anchor: Pos2, viewport: Rect, ppp: f32) {
        let new_scale = new_scale.clamp(0.01 / ppp, 64.0 / ppp);
        let centre = viewport.center() + self.view.pan;
        let new_centre = anchor - (anchor - centre) * (new_scale / self.view.scale);
        self.view.pan = new_centre - viewport.center();
        self.view.scale = new_scale;
        self.view.mode = ZoomMode::Custom;
    }

    fn clamp_pan(&mut self, img: Vec2, viewport: Rect) {
        let disp = img * self.view.scale;
        let max = ((disp - viewport.size()) / 2.0).max(Vec2::ZERO);
        self.view.pan = self.view.pan.clamp(-max, max);
    }

    // ---------------------------------------------------------------- actions

    fn apply(&mut self, action: Action, ctx: &egui::Context, viewport: Rect) {
        let leaves = matches!(action, Action::Next | Action::Prev | Action::First | Action::Last | Action::OpenDialog);
        if leaves && self.editor.as_ref().is_some_and(Editor::changed) {
            self.confirm = Some(Confirm::Discard(Leave::Act(action)));
            return;
        }
        let ppp = ctx.pixels_per_point();
        let img = self.current().cloned().and_then(|p| self.image_size(&p));
        let now = ctx.input(|i| i.time);
        match action {
            Action::Next => self.step(1),
            Action::Prev => self.step(-1),
            Action::First => self.go_to(0),
            Action::Last => self.go_to(self.files.len().saturating_sub(1)),
            Action::Zoom(mode) => {
                self.view.mode = mode;
                self.view.pan = Vec2::ZERO;
            }
            Action::ToggleFitActual(anchor) => {
                let Some(img) = img else { return };
                let actual = 1.0 / ppp;
                if (self.view.scale - actual).abs() < 1e-4 {
                    self.view.mode = ZoomMode::Auto;
                    self.view.pan = Vec2::ZERO;
                } else {
                    self.zoom_to(actual, anchor.unwrap_or(viewport.center()), viewport, ppp);
                    self.view.mode = ZoomMode::Actual;
                    self.clamp_pan(img, viewport);
                }
            }
            Action::ZoomBy(factor, anchor) => {
                if img.is_some() {
                    let s = self.view.scale * factor;
                    self.zoom_to(s, anchor.unwrap_or(viewport.center()), viewport, ppp);
                }
            }
            Action::RotateCw | Action::RotateCcw if self.editor.is_some() => {
                if let Some(ed) = &mut self.editor {
                    ed.turn(action == Action::RotateCw);
                }
            }
            Action::Flip if self.editor.is_some() => {
                if let Some(ed) = &mut self.editor {
                    ed.flip();
                }
            }
            Action::RotateCw | Action::RotateCcw => {
                let d = if action == Action::RotateCw { 1 } else { 3 };
                self.view.rotation = (self.view.rotation + d) % 4;
                self.view.pan = Vec2::ZERO;
                if self.view.mode == ZoomMode::Custom {
                    self.view.mode = ZoomMode::Auto;
                }
            }
            Action::Flip => self.view.flip = !self.view.flip,
            Action::ToggleInfo => self.show_info = !self.show_info,
            Action::ToggleHelp => self.show_help = !self.show_help,
            Action::ToggleFullscreen => {
                let fs = ctx.input(|i| i.viewport().fullscreen.unwrap_or(false));
                ctx.send_viewport_cmd(ViewportCommand::Fullscreen(!fs));
            }
            Action::Escape => {
                if self.show_help {
                    self.show_help = false;
                } else if let Some(ed) = self.editor.as_mut().filter(|e| e.cropping) {
                    ed.cancel_crop();
                } else if ctx.input(|i| i.viewport().fullscreen.unwrap_or(false)) {
                    ctx.send_viewport_cmd(ViewportCommand::Fullscreen(false));
                } else if self.edit_mode {
                    self.apply(Action::ToggleEdit, ctx, viewport);
                }
            }
            Action::ToggleEdit => {
                if !self.edit_mode {
                    self.edit_mode = self.current().is_some();
                } else if self.editor.as_ref().is_some_and(Editor::changed) {
                    self.confirm = Some(Confirm::Discard(Leave::Act(Action::ToggleEdit)));
                } else {
                    self.edit_mode = false;
                    self.editor = None;
                }
            }
            Action::Save => match &self.editor {
                Some(ed) if !ed.changed() => self.toast = Some(("No changes to save".into(), now)),
                Some(ed) if !edit::can_write(&ed.path) => {
                    self.toast = Some(("UniView can't save in this file's format — use Save as".into(), now));
                }
                Some(_) => self.confirm = Some(Confirm::Overwrite),
                None => self.toast = Some(("Open the editor (E) to change the picture first".into(), now)),
            },
            Action::SaveAs => self.save_as(now),
            Action::Redo => {
                if let Some(ed) = &mut self.editor {
                    ed.redo();
                }
            }
            Action::ConfirmYes => match self.confirm.take() {
                Some(Confirm::Overwrite) => {
                    if let Some(path) = self.editor.as_ref().map(|e| e.path.clone()) {
                        self.start_save(path, now);
                    }
                }
                Some(Confirm::Discard(leave)) => {
                    self.editor = None;
                    match leave {
                        Leave::Act(Action::ToggleEdit) => self.edit_mode = false,
                        Leave::Act(a) => self.apply(a, ctx, viewport),
                        Leave::Open(path) => self.open(path),
                        Leave::Quit => {
                            self.quitting = true;
                            ctx.send_viewport_cmd(ViewportCommand::Close);
                        }
                    }
                }
                None => {}
            },
            Action::ConfirmNo => self.confirm = None,
            Action::OpenDialog => {
                let mut dialog = rfd::FileDialog::new()
                    .set_title("Open image")
                    .add_filter("Images", library::EXTENSIONS)
                    .add_filter("All files", &["*"]);
                if let Some(dir) = self.current().and_then(|p| p.parent()) {
                    dialog = dialog.set_directory(dir);
                }
                if let Some(path) = dialog.pick_file() {
                    self.open(path);
                }
            }
            Action::ShowInExplorer => {
                if let Some(p) = self.current() {
                    show_in_explorer(p);
                }
            }
            Action::CopyPath => {
                if let Some(p) = self.current() {
                    ctx.copy_text(p.display().to_string());
                }
            }
            Action::Delete => {
                if let Some(p) = self.current().cloned() {
                    if self.settings.confirm_delete {
                        self.delete_prompt = Some(p);
                    } else {
                        self.delete_now(p, now);
                    }
                }
            }
            Action::ConfirmDelete => {
                if let Some(p) = self.delete_prompt.take() {
                    self.delete_now(p, now);
                }
            }
            Action::CancelDelete => self.delete_prompt = None,
            Action::UndoDelete => match &mut self.editor {
                Some(ed) => ed.undo(),
                None => self.undo_delete(now),
            },
            Action::SetConfirmDelete(on) => {
                self.settings.confirm_delete = on;
                self.settings.save();
                let msg = if on { "Delete will ask for confirmation" } else { "Delete will no longer ask (Ctrl+Z undoes a delete)" };
                self.toast = Some((msg.into(), now));
            }
        }
    }

    /// Move `path` to the Recycle Bin and show the next image.
    fn delete_now(&mut self, path: PathBuf, now: f64) {
        let name = file_name(&path);
        if let Err(e) = trash::delete(&path) {
            self.toast = Some((format!("Couldn't delete {name}: {e}"), now));
            return;
        }
        if let Some(i) = self.files.iter().position(|p| p == &path) {
            self.files.remove(i);
            if i < self.index || self.index >= self.files.len() {
                self.index = self.index.saturating_sub(1).min(self.files.len().saturating_sub(1));
            }
        }
        self.cache.remove(&path);
        if self.shown.as_ref() == Some(&path) {
            self.shown = None;
        }
        let mode = if self.view.mode == ZoomMode::Custom { ZoomMode::Auto } else { self.view.mode };
        self.view = View::new(mode);
        self.update_wanted();
        self.last_deleted = Some(path);
        self.toast = Some((format!("Moved {name} to the Recycle Bin   ·   Ctrl+Z to undo"), now));
    }

    /// Asks where to save an edited copy, then saves it.
    fn save_as(&mut self, now: f64) {
        let Some(ed) = &self.editor else {
            self.toast = Some(("Open the editor (E) to change the picture first".into(), now));
            return;
        };
        let path = ed.path.clone();
        let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "image".into());
        let ext = if edit::can_write(&path) {
            path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_else(|| "png".into())
        } else {
            "png".into()
        };
        let mut dialog = rfd::FileDialog::new()
            .set_title("Save a copy")
            .set_file_name(format!("{stem} (edited).{ext}"))
            .add_filter("JPEG", &["jpg", "jpeg"])
            .add_filter("PNG", &["png"])
            .add_filter("WebP (lossless)", &["webp"])
            .add_filter("TIFF", &["tif", "tiff"])
            .add_filter("BMP", &["bmp"]);
        if let Some(dir) = path.parent() {
            dialog = dialog.set_directory(dir);
        }
        // Windows' own dialog asks before replacing an existing file.
        let Some(mut dest) = dialog.save_file() else { return };
        if dest.extension().is_none() {
            dest.set_extension(&ext);
        }
        if !edit::can_write(&dest) {
            self.toast = Some(("UniView can't save in that format".into(), now));
            return;
        }
        self.start_save(dest, now);
    }

    /// Saves the edits (applied to the full-size original) to `dest` on a
    /// background thread.
    fn start_save(&mut self, dest: PathBuf, now: f64) {
        let Some(ed) = &self.editor else { return };
        if self.saving.is_some() {
            return;
        }
        let (src, edits) = (ed.path.clone(), ed.edits.clone());
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            let result = edit::save(&src, &edits, &dest);
            let _ = tx.send((dest, result));
        });
        self.saving = Some(rx);
        self.toast = Some(("Saving…".into(), now + 60.0));
    }

    fn finish_save(&mut self, now: f64) {
        let Some(rx) = &self.saving else { return };
        let Ok((dest, result)) = rx.try_recv() else { return };
        self.saving = None;
        let name = file_name(&dest);
        if let Err(e) = result {
            self.toast = Some((format!("Couldn't save {name}: {e}"), now));
            return;
        }
        if self.editor.as_ref().is_some_and(|e| e.path == dest) {
            // Replaced the original: show the saved picture, nothing left to lose.
            self.editor = None;
            self.cache.remove(&dest);
            self.toast = Some((format!("Saved {name}"), now));
        } else {
            self.toast = Some((format!("Saved a copy: {name}"), now));
        }
        if let Some(dir) = self.current().and_then(|p| p.parent()).map(Path::to_path_buf) {
            let current = self.current().cloned();
            if dest.parent() == Some(dir.as_path()) {
                self.files = library::scan_dir(&dir);
                if let Some(i) = current.and_then(|c| self.files.iter().position(|p| *p == c)) {
                    self.index = i;
                }
            }
        }
        self.update_wanted();
    }

    /// Restore the most recently deleted file from the Recycle Bin.
    fn undo_delete(&mut self, now: f64) {
        let Some(path) = self.last_deleted.take() else {
            self.toast = Some(("Nothing to undo".into(), now));
            return;
        };
        let name = file_name(&path);
        let parent = path.parent().map(|p| p.to_string_lossy().to_lowercase()).unwrap_or_default();
        let item = trash::os_limited::list().ok().and_then(|items| {
            items
                .into_iter()
                .filter(|it| {
                    it.name.to_string_lossy().eq_ignore_ascii_case(&name)
                        && it.original_parent.to_string_lossy().to_lowercase() == parent
                })
                .max_by_key(|it| it.time_deleted)
        });
        let Some(item) = item else {
            self.toast = Some((format!("{name} is no longer in the Recycle Bin"), now));
            return;
        };
        if let Err(e) = trash::os_limited::restore_all([item]) {
            self.toast = Some((format!("Couldn't restore {name}: {e}"), now));
            return;
        }
        // Rebuild the list so the file returns to its natural position.
        if let Some(dir) = path.parent() {
            self.files = library::scan_dir(dir);
        }
        if let Some(i) = self.files.iter().position(|p| p == &path) {
            self.index = i;
        }
        let mode = if self.view.mode == ZoomMode::Custom { ZoomMode::Auto } else { self.view.mode };
        self.view = View::new(mode);
        self.update_wanted();
        self.toast = Some((format!("Restored {name}"), now));
    }

    fn collect_input(&mut self, ctx: &egui::Context, viewport: Rect, actions: &mut Vec<Action>) {
        // While a question is open, only Enter / Esc mean anything.
        if self.confirm.is_some() {
            ctx.input(|i| {
                if i.key_pressed(Key::Enter) {
                    actions.push(Action::ConfirmYes);
                } else if i.key_pressed(Key::Escape) {
                    actions.push(Action::ConfirmNo);
                }
            });
            return;
        }
        if let Some(ed) = self.editor.as_mut().filter(|e| e.cropping)
            && ctx.input(|i| i.key_pressed(Key::Enter))
        {
            ed.finish_crop();
        }
        // While the delete dialog is open, only Enter / Esc mean anything.
        if self.delete_prompt.is_some() {
            ctx.input(|i| {
                if i.key_pressed(Key::Enter) {
                    actions.push(Action::ConfirmDelete);
                } else if i.key_pressed(Key::Escape) {
                    actions.push(Action::CancelDelete);
                }
            });
            return;
        }
        let pointer_over = ctx.input(|i| i.pointer.hover_pos()).filter(|p| viewport.contains(*p));
        let editing = self.edit_mode;
        ctx.input(|i| {
            // Each key press carries the modifiers held at that moment; use those
            // rather than the current state so quick chords (Ctrl+Z) are never missed.
            let presses: Vec<(Key, egui::Modifiers)> = i
                .events
                .iter()
                .filter_map(|e| match e {
                    Event::Key { key, pressed: true, modifiers, .. } => Some((*key, *modifiers)),
                    _ => None,
                })
                .collect();
            // plain key (no Ctrl/Alt), any Shift
            let pressed = |k: Key| presses.iter().any(|(key, m)| *key == k && !m.command && !m.alt);
            let shifted = |k: Key| presses.iter().any(|(key, m)| *key == k && m.shift && !m.command && !m.alt);
            let ctrl_key = |k: Key| presses.iter().any(|(key, m)| *key == k && m.command && !m.shift && !m.alt);
            let ctrl_shift = |k: Key| presses.iter().any(|(key, m)| *key == k && m.command && m.shift);
            let alt_key = |k: Key| presses.iter().any(|(key, m)| *key == k && m.alt);

            if pressed(Key::Delete) {
                actions.push(Action::Delete);
            }
            if ctrl_key(Key::Z) {
                actions.push(Action::UndoDelete);
            }
            if ctrl_key(Key::Y) || ctrl_shift(Key::Z) {
                actions.push(Action::Redo);
            }
            if ctrl_key(Key::S) {
                actions.push(Action::Save);
            }
            if ctrl_shift(Key::S) {
                actions.push(Action::SaveAs);
            }
            if pressed(Key::E) {
                actions.push(Action::ToggleEdit);
            }
            if pressed(Key::ArrowRight) || pressed(Key::PageDown) {
                actions.push(Action::Next);
            }
            if pressed(Key::ArrowLeft) || pressed(Key::PageUp) {
                actions.push(Action::Prev);
            }
            if pressed(Key::Home) {
                actions.push(Action::First);
            }
            if pressed(Key::End) {
                actions.push(Action::Last);
            }
            if pressed(Key::F11) || pressed(Key::F) || alt_key(Key::Enter) {
                actions.push(Action::ToggleFullscreen);
            }
            if pressed(Key::Escape) {
                actions.push(Action::Escape);
            }
            if ctrl_key(Key::O) {
                actions.push(Action::OpenDialog);
            }
            if ctrl_key(Key::E) {
                actions.push(Action::ShowInExplorer);
            }
            if ctrl_shift(Key::C) {
                actions.push(Action::CopyPath);
            }
            if pressed(Key::Num0) {
                actions.push(Action::Zoom(ZoomMode::Auto));
            }
            if pressed(Key::Num1) {
                actions.push(Action::Zoom(ZoomMode::Actual));
            }
            if pressed(Key::Num2) {
                actions.push(Action::Zoom(ZoomMode::Fit));
            }
            if pressed(Key::Num3) {
                actions.push(Action::Zoom(ZoomMode::Fill));
            }
            if pressed(Key::Plus) || pressed(Key::Equals) {
                actions.push(Action::ZoomBy(1.25, None));
            }
            if pressed(Key::Minus) {
                actions.push(Action::ZoomBy(0.8, None));
            }
            if pressed(Key::R) {
                actions.push(if shifted(Key::R) { Action::RotateCcw } else { Action::RotateCw });
            }
            if pressed(Key::H) {
                actions.push(Action::Flip);
            }
            if pressed(Key::I) {
                actions.push(Action::ToggleInfo);
            }
            if pressed(Key::F1) || pressed(Key::Questionmark) {
                actions.push(Action::ToggleHelp);
            }
            if i.pointer.button_pressed(PointerButton::Extra1) {
                actions.push(Action::Prev);
            }
            if i.pointer.button_pressed(PointerButton::Extra2) {
                actions.push(Action::Next);
            }

            // Mouse wheel (with or without Ctrl) and touchpad pinch: zoom at the cursor.
            for ev in &i.events {
                match ev {
                    Event::MouseWheel { unit, delta, .. } if pointer_over.is_some() && !editing => {
                        let notches = match unit {
                            MouseWheelUnit::Line => delta.y,
                            MouseWheelUnit::Page => delta.y * 3.0,
                            MouseWheelUnit::Point => delta.y / 50.0,
                        };
                        if notches != 0.0 {
                            actions.push(Action::ZoomBy(1.2f32.powf(notches), pointer_over));
                        }
                    }
                    Event::Zoom(f) if pointer_over.is_some() && !editing => {
                        actions.push(Action::ZoomBy(*f, pointer_over));
                    }
                    _ => {}
                }
            }
        });
        let dropped: Vec<PathBuf> =
            ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).collect());
        if let Some(p) = dropped.into_iter().next() {
            if self.editor.as_ref().is_some_and(Editor::changed) {
                self.confirm = Some(Confirm::Discard(Leave::Open(p)));
            } else {
                self.open(p);
            }
        }
    }

    // ---------------------------------------------------------------- drawing

    fn ensure_texture(
        ctx: &egui::Context,
        entry: &mut Entry,
        name: &str,
        needed_px: f32,
        texel_px: f32,
    ) -> Option<egui::TextureId> {
        let Entry::Ready { data, textures, nearest } = entry else { return None };
        // Pixel-art friendly: show crisp pixels when strongly magnified.
        if texel_px >= 3.0 {
            let tex = nearest.get_or_insert_with(|| {
                ctx.load_texture(format!("{name}#nearest"), data.levels[0].clone(), NEAREST)
            });
            return Some(tex.id());
        }
        // Smallest level that is still at least as wide as the on-screen image.
        let mut level = 0;
        for (i, l) in data.levels.iter().enumerate() {
            if l.size[0] as f32 >= needed_px {
                level = i;
            } else {
                break;
            }
        }
        let tex = textures[level].get_or_insert_with(|| {
            ctx.load_texture(format!("{name}#{level}"), data.levels[level].clone(), LINEAR)
        });
        Some(tex.id())
    }

    fn draw_image(&mut self, ui: &egui::Ui, path: &Path, viewport: Rect) {
        let ctx = ui.ctx().clone();
        let ppp = ctx.pixels_per_point();
        let Some(img) = self.image_size(path) else { return };

        if let Some(s) = Self::mode_scale(self.view.mode, img, viewport, ppp) {
            self.view.scale = s;
        }
        self.clamp_pan(img, viewport);

        let disp = img * self.view.scale;
        let rect = Rect::from_center_size(viewport.center() + self.view.pan, disp);
        let painter = ui.painter().with_clip_rect(viewport);

        let Some(Entry::Ready { data, .. }) = self.cache.get(path) else { return };
        let has_alpha = data.has_alpha;
        let orig_w = data.orig_size[0] as f32;
        let level0_w = data.levels[0].size[0] as f32;
        let needed_px = orig_w * self.view.scale * ppp;
        let texel_px = needed_px / level0_w;

        if has_alpha {
            let vis = rect.intersect(viewport);
            if vis.is_positive() {
                let uv = Rect::from_min_max(
                    (vis.min.to_vec2() / 16.0).to_pos2(),
                    (vis.max.to_vec2() / 16.0).to_pos2(),
                );
                painter.image(self.checker.id(), vis, uv, Color32::WHITE);
            }
        }

        let name = path.display().to_string();
        let entry = self.cache.get_mut(path).unwrap();
        let Some(tex) = Self::ensure_texture(&ctx, entry, &name, needed_px, texel_px) else { return };

        // Corners of the on-screen rect (TL, TR, BR, BL) get the texture
        // corners rotated by the view rotation.
        let uvs = [pos2(0.0, 0.0), pos2(1.0, 0.0), pos2(1.0, 1.0), pos2(0.0, 1.0)];
        let mut corners = [rect.left_top(), rect.right_top(), rect.right_bottom(), rect.left_bottom()];
        if self.view.flip {
            corners.swap(0, 1);
            corners.swap(2, 3);
        }
        let mut mesh = Mesh::with_texture(tex);
        for (i, pos) in corners.iter().enumerate() {
            let uv = uvs[(i + 4 - self.view.rotation as usize) % 4];
            mesh.vertices.push(egui::epaint::Vertex { pos: *pos, uv, color: Color32::WHITE });
        }
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(0, 2, 3);
        painter.add(mesh);
    }

    /// Upload the fitting texture level of the neighbours ahead of time so
    /// that Next/Prev show the image in the very first frame.
    fn prepare_neighbours(&mut self, ctx: &egui::Context, viewport: Rect) {
        let ppp = ctx.pixels_per_point();
        for path in self.window().into_iter().skip(1).take(2) {
            let Some(Entry::Ready { data, .. }) = self.cache.get(&path) else { continue };
            let [w, h] = data.orig_size;
            let img = vec2(w as f32, h as f32);
            let mode = if self.view.mode == ZoomMode::Custom { ZoomMode::Auto } else { self.view.mode };
            let Some(scale) = Self::mode_scale(mode, img, viewport, ppp) else { continue };
            let needed = w as f32 * scale * ppp;
            let texel = needed / data.levels[0].size[0] as f32;
            let name = path.display().to_string();
            let entry = self.cache.get_mut(&path).unwrap();
            Self::ensure_texture(ctx, entry, &name, needed, texel);
        }
    }

    fn draw_empty(&self, ui: &egui::Ui, viewport: Rect, open_clicked: &mut bool) {
        let p = ui.painter();
        let c = viewport.center();
        let logo = Rect::from_center_size(c - vec2(0.0, 70.0), Vec2::splat(140.0));
        p.image(self.logo.id(), logo, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);

        let font = FontId::proportional(40.0);
        let uni = p.layout_no_wrap("Uni".into(), font.clone(), theme::GOLD);
        let view = p.layout_no_wrap("View".into(), font, theme::TEXT);
        let total = uni.size().x + view.size().x;
        let y = logo.bottom() + 14.0;
        let x = c.x - total / 2.0;
        let uw = uni.size().x;
        p.galley(pos2(x, y), uni, theme::GOLD);
        p.galley(pos2(x + uw, y), view, theme::TEXT);

        p.text(
            pos2(c.x, y + 62.0),
            Align2::CENTER_CENTER,
            "Drop an image or folder here, or press Ctrl+O",
            FontId::proportional(15.0),
            theme::MUTED,
        );

        let btn = Rect::from_center_size(pos2(c.x, y + 108.0), vec2(150.0, 38.0));
        let r = ui.interact(btn, Id::unique("open-btn"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        let fill = if r.hovered() { theme::HOVER } else { theme::RAISED };
        p.rect_filled(btn, 6.0, fill);
        p.rect_stroke(btn, 6.0, Stroke::new(1.0, theme::GOLD), StrokeKind::Inside);
        p.text(btn.center(), Align2::CENTER_CENTER, "Open image…", FontId::proportional(15.0), theme::GOLD_BRIGHT);
        if r.clicked() {
            *open_clicked = true;
        }
    }

    fn draw_message(ui: &egui::Ui, viewport: Rect, title: &str, detail: &str) {
        let p = ui.painter();
        let c = viewport.center();
        p.text(c - vec2(0.0, 14.0), Align2::CENTER_CENTER, title, FontId::proportional(20.0), theme::GOLD);
        p.text(c + vec2(0.0, 16.0), Align2::CENTER_CENTER, detail, FontId::proportional(14.0), theme::MUTED);
    }

    fn status_text(&self, ppp: f32) -> Option<String> {
        let path = self.current()?;
        let mut parts = vec![file_name(path), format!("{} / {}", self.index + 1, self.files.len())];
        if let Some(Entry::Ready { data, .. }) = self.cache.get(path) {
            parts.push(format!("{} × {}", data.orig_size[0], data.orig_size[1]));
            parts.push(human_size(data.file_size));
            parts.push(data.format.clone());
            parts.push(format!("{:.0}%", self.view.scale * ppp * 100.0));
        }
        Some(parts.join("   ·   "))
    }

    fn draw_status(&self, ui: &egui::Ui, viewport: Rect, alpha: f32) {
        let Some(text) = self.status_text(ui.ctx().pixels_per_point()) else { return };
        let p = ui.painter();
        let galley = p.layout_no_wrap(text, FontId::proportional(13.0), theme::fade(theme::TEXT, alpha));
        let pos = viewport.left_top() + vec2(14.0, 12.0);
        let bg = Rect::from_min_size(pos, galley.size()).expand2(vec2(10.0, 6.0));
        p.rect_filled(bg, 6.0, theme::fade(Color32::from_rgba_unmultiplied(0x0F, 0x3D, 0x2E, 215), alpha));
        p.galley(pos, galley, theme::TEXT);
    }

    /// The floating bar of square buttons. Returns true if the pointer is over it.
    fn draw_bar(&self, ui: &egui::Ui, viewport: Rect, alpha: f32, fullscreen: bool, actions: &mut Vec<Action>) -> bool {
        let has_image = self.current().is_some();
        // (icon, tooltip, action, enabled, active)
        let buttons: [(Icon, &str, Option<Action>, bool, bool); 9] = [
            (Icon::Prev, "Previous  (←)", Some(Action::Prev), has_image, false),
            (Icon::Next, "Next  (→)", Some(Action::Next), has_image, false),
            (Icon::Fit, "Fit to window  (2)", Some(Action::Zoom(ZoomMode::Fit)), has_image && !self.edit_mode,
                self.view.mode == ZoomMode::Fit),
            (Icon::Actual, "Actual size 100%  (1)", Some(Action::Zoom(ZoomMode::Actual)), has_image && !self.edit_mode,
                self.view.mode == ZoomMode::Actual),
            (Icon::Rotate, "Rotate view  (R / Shift+R)", Some(Action::RotateCw), has_image, false),
            (Icon::Adjust, "Edit photo  (E)", Some(Action::ToggleEdit), has_image, self.edit_mode),
            (Icon::Info, "Show info  (I)", Some(Action::ToggleInfo), true, self.show_info),
            (Icon::Delete, "Delete  (Del)", Some(Action::Delete), has_image, false),
            (Icon::Fullscreen, "Fullscreen  (F11)", Some(Action::ToggleFullscreen), true, fullscreen),
        ];
        let n = buttons.len() as f32;
        let pad = 8.0;
        let size = vec2(n * BUTTON + (n - 1.0) * BUTTON_GAP + 2.0 * pad, BUTTON + 2.0 * pad);
        let bar = Rect::from_center_size(pos2(viewport.center().x, viewport.bottom() - 24.0 - size.y / 2.0), size);
        let p = ui.painter();
        p.rect_filled(bar, 10.0, theme::fade(Color32::from_rgba_unmultiplied(0x0F, 0x3D, 0x2E, 230), alpha));
        p.rect_stroke(bar, 10.0, Stroke::new(1.0, theme::fade(theme::GOLD_DEEP, alpha * 0.6)), StrokeKind::Inside);

        let mut over = ui.ctx().input(|i| i.pointer.hover_pos()).is_some_and(|p| bar.contains(p));
        for (k, (icon, tip, action, enabled, active)) in buttons.into_iter().enumerate() {
            let min = bar.min + vec2(pad + k as f32 * (BUTTON + BUTTON_GAP), pad);
            let r = Rect::from_min_size(min, Vec2::splat(BUTTON));
            let active = active && enabled && has_image;
            let resp = ui.interact(r, Id::unique(("bar-btn", k)), Sense::click());
            let hovered = resp.hovered() && enabled;
            over |= resp.hovered();
            let fill = match (enabled, hovered) {
                (true, true) => theme::HOVER,
                _ => theme::RAISED,
            };
            p.rect_filled(r, 6.0, theme::fade(fill, alpha));
            if active {
                p.rect_stroke(r, 6.0, Stroke::new(1.5, theme::fade(theme::GOLD, alpha)), StrokeKind::Inside);
            }
            let color = if !enabled {
                theme::fade(theme::MUTED, 0.45 * alpha)
            } else if active || hovered {
                theme::fade(theme::GOLD_BRIGHT, alpha)
            } else {
                theme::fade(theme::TEXT, alpha)
            };
            icons::paint(p, icon, r.center(), color);
            let resp = resp.on_hover_text(tip);
            if enabled {
                let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
                if resp.clicked()
                    && let Some(a) = action
                {
                    actions.push(a);
                }
            }
        }
        over
    }

    fn draw_delete_dialog(&self, ui: &egui::Ui, viewport: Rect, actions: &mut Vec<Action>) {
        let Some(path) = &self.delete_prompt else { return };
        let p = ui.painter();
        // Dim the background and swallow clicks on it (click outside = cancel).
        p.rect_filled(viewport, 0.0, Color32::from_black_alpha(140));
        if ui.interact(viewport, Id::unique("delete-backdrop"), Sense::click()).clicked() {
            actions.push(Action::CancelDelete);
        }

        let panel = Rect::from_center_size(viewport.center(), vec2(420.0, 196.0));
        ui.interact(panel, Id::unique("delete-panel"), Sense::click()); // clicks inside don't cancel
        p.rect_filled(panel, 10.0, theme::SURFACE);
        p.rect_stroke(panel, 10.0, Stroke::new(1.0, theme::GOLD_DEEP), StrokeKind::Inside);

        let left = panel.left() + 24.0;
        p.text(pos2(left, panel.top() + 28.0), Align2::LEFT_CENTER, "Delete this file?", FontId::proportional(18.0), theme::GOLD);
        let mut name = file_name(path);
        if name.chars().count() > 46 {
            name = format!("{}…", name.chars().take(45).collect::<String>());
        }
        p.text(pos2(left, panel.top() + 60.0), Align2::LEFT_CENTER, name, FontId::proportional(15.0), theme::TEXT);
        p.text(
            pos2(left, panel.top() + 84.0),
            Align2::LEFT_CENTER,
            "It will be moved to the Recycle Bin.",
            FontId::proportional(13.0),
            theme::MUTED,
        );

        // "Always ask" checkbox
        let on = self.settings.confirm_delete;
        let box_rect = Rect::from_min_size(pos2(left, panel.top() + 108.0), Vec2::splat(16.0));
        let label_rect = Rect::from_min_max(box_rect.min, pos2(left + 260.0, box_rect.bottom()));
        let r = ui.interact(label_rect, Id::unique("delete-ask"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        p.rect_filled(box_rect, 3.0, if r.hovered() { theme::HOVER } else { theme::RAISED });
        p.rect_stroke(box_rect, 3.0, Stroke::new(1.0, theme::GOLD), StrokeKind::Inside);
        if on {
            let c = box_rect.center();
            p.add(egui::Shape::line(
                vec![c + vec2(-4.5, 0.0), c + vec2(-1.5, 3.5), c + vec2(4.5, -4.0)],
                Stroke::new(2.0, theme::GOLD_BRIGHT),
            ));
        }
        p.text(
            pos2(box_rect.right() + 10.0, box_rect.center().y),
            Align2::LEFT_CENTER,
            "Always ask before deleting",
            FontId::proportional(14.0),
            theme::TEXT,
        );
        if r.clicked() {
            actions.push(Action::SetConfirmDelete(!on));
        }

        // Buttons
        let bw = vec2(150.0, 36.0);
        let cancel = Rect::from_min_size(pos2(panel.right() - 24.0 - bw.x, panel.bottom() - 20.0 - bw.y), bw);
        let delete = cancel.translate(vec2(-(bw.x + 10.0), 0.0));
        for (rect, label, action, primary) in [
            (delete, "Delete   (Enter)", Action::ConfirmDelete, true),
            (cancel, "Cancel   (Esc)", Action::CancelDelete, false),
        ] {
            let id = Id::unique(("delete-btn", primary));
            let r = ui.interact(rect, id, Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
            let fill = match (primary, r.hovered()) {
                (true, false) => theme::DANGER,
                (true, true) => theme::DANGER_HOVER,
                (false, false) => theme::RAISED,
                (false, true) => theme::HOVER,
            };
            p.rect_filled(rect, 6.0, fill);
            if primary {
                p.rect_stroke(rect, 6.0, Stroke::new(1.5, theme::GOLD_BRIGHT), StrokeKind::Inside);
            }
            p.text(rect.center(), Align2::CENTER_CENTER, label, FontId::proportional(14.0), theme::TEXT);
            if r.clicked() {
                actions.push(action);
            }
        }
    }

    /// "Replace the original?" / "Lose your edits?"
    fn draw_confirm(&self, ui: &egui::Ui, viewport: Rect, actions: &mut Vec<Action>) {
        let Some(confirm) = &self.confirm else { return };
        let name = self.editor.as_ref().map(|e| file_name(&e.path)).unwrap_or_default();
        let quitting = matches!(confirm, Confirm::Discard(Leave::Quit));
        let (title, line1, line2, yes, danger) = match confirm {
            Confirm::Overwrite => (
                "Replace the original?",
                name,
                "The edited picture will be saved over it. This can't be undone.".to_string(),
                "Replace   (Enter)",
                true,
            ),
            Confirm::Discard(_) => (
                "Lose your edits?",
                name,
                "They haven't been saved. Use Save or Save as to keep them.".to_string(),
                if quitting { "Close anyway   (Enter)" } else { "Lose edits   (Enter)" },
                true,
            ),
        };
        let p = ui.painter();
        p.rect_filled(viewport, 0.0, Color32::from_black_alpha(140));
        if ui.interact(viewport, Id::unique("confirm-backdrop"), Sense::click()).clicked() {
            actions.push(Action::ConfirmNo);
        }
        let panel = Rect::from_center_size(viewport.center(), vec2(460.0, 170.0));
        ui.interact(panel, Id::unique("confirm-panel"), Sense::click());
        p.rect_filled(panel, 10.0, theme::SURFACE);
        p.rect_stroke(panel, 10.0, Stroke::new(1.0, theme::GOLD_DEEP), StrokeKind::Inside);
        let left = panel.left() + 24.0;
        p.text(pos2(left, panel.top() + 28.0), Align2::LEFT_CENTER, title, FontId::proportional(18.0), theme::GOLD);
        let mut name = line1;
        if name.chars().count() > 50 {
            name = format!("{}…", name.chars().take(49).collect::<String>());
        }
        p.text(pos2(left, panel.top() + 60.0), Align2::LEFT_CENTER, name, FontId::proportional(15.0), theme::TEXT);
        p.text(pos2(left, panel.top() + 84.0), Align2::LEFT_CENTER, line2, FontId::proportional(13.0), theme::MUTED);
        let bw = vec2(170.0, 36.0);
        let no = Rect::from_min_size(pos2(panel.right() - 24.0 - 140.0, panel.bottom() - 20.0 - bw.y), vec2(140.0, bw.y));
        let yes_rect = Rect::from_min_size(pos2(no.left() - 10.0 - bw.x, no.top()), bw);
        for (rect, label, action, primary) in [(yes_rect, yes, Action::ConfirmYes, true), (no, "Cancel   (Esc)", Action::ConfirmNo, false)] {
            let r = ui.interact(rect, Id::unique(("confirm-btn", primary)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
            let fill = match (primary && danger, r.hovered()) {
                (true, false) => theme::DANGER,
                (true, true) => theme::DANGER_HOVER,
                (false, false) => theme::RAISED,
                (false, true) => theme::HOVER,
            };
            p.rect_filled(rect, 6.0, fill);
            if primary {
                p.rect_stroke(rect, 6.0, Stroke::new(1.5, theme::GOLD_BRIGHT), StrokeKind::Inside);
            }
            p.text(rect.center(), Align2::CENTER_CENTER, label, FontId::proportional(14.0), theme::TEXT);
            if r.clicked() {
                actions.push(action);
            }
        }
    }

    /// Short notice at the bottom of the window that fades out after a few seconds.
    fn draw_toast(&mut self, ui: &egui::Ui, viewport: Rect, now: f64) {
        const SHOW: f64 = 4.0;
        const FADE: f64 = 0.5;
        let Some((text, since)) = &self.toast else { return };
        let age = now - since;
        if age > SHOW {
            self.toast = None;
            return;
        }
        let alpha = ((SHOW - age) / FADE).min(1.0) as f32;
        let p = ui.painter();
        let galley = p.layout_no_wrap(text.clone(), FontId::proportional(14.0), theme::TEXT);
        let centre = pos2(viewport.center().x, viewport.bottom() - 112.0);
        let rect = Rect::from_center_size(centre, galley.size()).expand2(vec2(16.0, 9.0));
        p.rect_filled(rect, 8.0, theme::fade(theme::SURFACE, alpha));
        p.rect_stroke(rect, 8.0, Stroke::new(1.0, theme::fade(theme::GOLD, alpha)), StrokeKind::Inside);
        p.galley(rect.min + vec2(16.0, 9.0), galley, theme::fade(theme::TEXT, alpha));
        ui.ctx().request_repaint_after(Duration::from_millis(50));
    }

    fn draw_help(&self, ui: &egui::Ui, viewport: Rect) {
        const ROWS: &[(&str, &str)] = &[
            ("→  /  PageDown", "Next image"),
            ("←  /  PageUp", "Previous image"),
            ("Home  /  End", "First / last image"),
            ("Click left / right edge", "Previous / next"),
            ("Mouse side buttons", "Previous / next"),
            ("Mouse wheel  /  +  /  −", "Zoom at cursor"),
            ("Double-click", "Toggle fit / 100%"),
            ("Drag", "Pan"),
            ("0  /  1  /  2  /  3", "Auto  /  100%  /  Fit  /  Fill"),
            ("E", "Edit photo (crop, light, colour, curves)"),
            ("Ctrl+S  /  Ctrl+Shift+S", "Save (replaces)  /  Save as"),
            ("Ctrl+Z  /  Ctrl+Y", "Undo / redo an edit"),
            ("Hold \\", "Compare with the original"),
            ("R  /  Shift+R  /  H", "Rotate right / left, flip"),
            ("F11  /  F  /  Esc", "Fullscreen on / off"),
            ("I", "Show / hide info"),
            ("Ctrl+O", "Open file"),
            ("Ctrl+E", "Show in Explorer"),
            ("Ctrl+Shift+C", "Copy file path"),
            ("Delete", "Move to Recycle Bin"),
            ("Ctrl+Z", "Undo delete"),
            ("F1  /  ?", "This help"),
        ];
        let p = ui.painter();
        p.rect_filled(viewport, 0.0, Color32::from_black_alpha(150));
        let row_h = 24.0;
        let panel = Rect::from_center_size(viewport.center(), vec2(520.0, 70.0 + ROWS.len() as f32 * row_h));
        p.rect_filled(panel, 10.0, theme::SURFACE);
        p.rect_stroke(panel, 10.0, Stroke::new(1.0, theme::GOLD_DEEP), StrokeKind::Inside);
        p.text(panel.left_top() + vec2(24.0, 22.0), Align2::LEFT_CENTER, "Keyboard & mouse", FontId::proportional(18.0), theme::GOLD);
        for (k, (keys, what)) in ROWS.iter().enumerate() {
            let y = panel.top() + 58.0 + k as f32 * row_h;
            p.text(pos2(panel.left() + 24.0, y), Align2::LEFT_CENTER, keys, FontId::monospace(13.0), theme::GOLD_BRIGHT);
            p.text(pos2(panel.left() + 300.0, y), Align2::LEFT_CENTER, what, FontId::proportional(14.0), theme::TEXT);
        }
    }
}

impl eframe::App for UniView {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if !self.max_side_set {
            let max = ctx.input(|i| i.max_texture_side) as u32;
            self.loader.set_max_side(max.max(2048));
            self.max_side_set = true;
        }
        if let Some(p) = self.pending_open.take() {
            self.open(p);
        }
        self.receive();

        let viewport = ui.max_rect();
        let now = ctx.input(|i| i.time);
        let mut actions = Vec::new();
        self.collect_input(&ctx, viewport, &mut actions);

        // Activity tracking for auto-hiding the controls.
        if ctx.input(|i| i.pointer.delta() != Vec2::ZERO || i.pointer.any_down() || !i.events.is_empty()) {
            self.last_activity = now;
        }

        self.finish_save(now);
        // Closing the window (X, Alt+F4, taskbar) with unsaved edits: ask first.
        if ctx.input(|i| i.viewport().close_requested())
            && !self.quitting
            && self.editor.as_ref().is_some_and(Editor::changed)
        {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.confirm = Some(Confirm::Discard(Leave::Quit));
        }
        // The editor follows the shown image (a fresh one for each picture).
        if self.edit_mode {
            match (self.current().cloned(), &self.editor) {
                (None, _) => self.edit_mode = false,
                (Some(p), ed) if ed.as_ref().is_none_or(|e| e.path != p) => {
                    if let Some(Entry::Ready { data, .. }) = self.cache.get(&p) {
                        let first = ed.is_none();
                        let (turns, flip) = if first { (self.view.rotation, self.view.flip) } else { (0, false) };
                        self.editor = Some(Editor::new(&ctx, p, &data.levels, turns, flip));
                        self.view.rotation = 0;
                        self.view.flip = false;
                    }
                }
                _ => {}
            }
        } else {
            self.editor = None;
        }
        let full = viewport;
        let viewport = if self.edit_mode {
            Rect::from_min_max(viewport.min, pos2(viewport.right() - editor::PANEL_WIDTH, viewport.bottom()))
        } else {
            viewport
        };

        ui.painter().rect_filled(full, 0.0, theme::CANVAS);
        let response = ui.allocate_rect(viewport, Sense::click_and_drag());
        let fullscreen = ctx.input(|i| i.viewport().fullscreen.unwrap_or(false));

        // ---- image area
        let current = self.current().cloned();
        let mut open_clicked = false;
        match current.as_ref().map(|p| (p, self.cache.contains_key(p))) {
            None => self.draw_empty(ui, viewport, &mut open_clicked),
            Some((path, true)) => {
                if let Some(Entry::Failed(err)) = self.cache.get(path) {
                    Self::draw_message(ui, viewport, "Can't open this image", err);
                } else if let Some(ed) = self.editor.as_mut().filter(|e| &e.path == path) {
                    self.shown = Some(path.clone());
                    ed.update(&ctx);
                    ed.draw_picture(ui, viewport);
                } else {
                    self.shown = Some(path.clone());
                    self.draw_image(ui, path, viewport);
                    self.prepare_neighbours(&ctx, viewport);
                }
            }
            Some((_, false)) => {
                // Still decoding: keep the previous picture on screen.
                if let Some(prev) = self.shown.clone().filter(|p| self.cache.contains_key(p)) {
                    self.draw_image(ui, &prev, viewport);
                }
                ctx.request_repaint_after(Duration::from_millis(100));
            }
        }
        if open_clicked {
            actions.push(Action::OpenDialog);
        }

        // ---- pointer interaction on the image
        let has_image = current.is_some();
        if has_image && !self.edit_mode {
            if response.dragged_by(PointerButton::Primary) {
                self.view.pan += response.drag_delta();
                ctx.set_cursor_icon(CursorIcon::Grabbing);
            }
            let pos = response.interact_pointer_pos();
            let edge = pos.and_then(|p| {
                let x = (p.x - viewport.left()) / viewport.width();
                if x < EDGE_ZONE {
                    Some(Action::Prev)
                } else if x > 1.0 - EDGE_ZONE {
                    Some(Action::Next)
                } else {
                    None
                }
            });
            if response.double_clicked() && edge.is_none() {
                actions.push(Action::ToggleFitActual(pos));
            } else if response.clicked()
                && let Some(a) = edge
            {
                actions.push(a);
            }
        }

        let confirm_delete = self.settings.confirm_delete;
        let edit_mode = self.edit_mode;
        let changed = self.editor.as_ref().is_some_and(Editor::changed);
        response.context_menu(|ui| {
            ui.set_min_width(240.0);
            let item = |ui: &mut egui::Ui, actions: &mut Vec<Action>, label: &str, shortcut: &str, a: Action| {
                let shortcut = egui::RichText::new(shortcut).color(theme::GOLD);
                if ui.add(egui::Button::new(label).shortcut_text(shortcut)).clicked() {
                    actions.push(a);
                    ui.close();
                }
            };
            let a = &mut actions;
            item(ui, a, "Open…", "Ctrl+O", Action::OpenDialog);
            if has_image {
                ui.separator();
                item(ui, a, "Next", "→", Action::Next);
                item(ui, a, "Previous", "←", Action::Prev);
                ui.separator();
                item(ui, a, "Fit to window", "2", Action::Zoom(ZoomMode::Fit));
                item(ui, a, "Auto (small images at 100%)", "0", Action::Zoom(ZoomMode::Auto));
                item(ui, a, "Actual size", "1", Action::Zoom(ZoomMode::Actual));
                item(ui, a, "Fill window", "3", Action::Zoom(ZoomMode::Fill));
                item(ui, a, "Rotate right", "R", Action::RotateCw);
                item(ui, a, "Rotate left", "Shift+R", Action::RotateCcw);
                item(ui, a, "Flip", "H", Action::Flip);
                ui.separator();
                item(ui, a, if edit_mode { "Close the editor" } else { "Edit photo" }, "E", Action::ToggleEdit);
                ui.add_enabled_ui(changed, |ui| item(ui, a, "Save", "Ctrl+S", Action::Save));
                ui.add_enabled_ui(edit_mode, |ui| item(ui, a, "Save as…", "Ctrl+Shift+S", Action::SaveAs));
                ui.separator();
                item(ui, a, "Show in Explorer", "Ctrl+E", Action::ShowInExplorer);
                item(ui, a, "Copy file path", "Ctrl+Shift+C", Action::CopyPath);
                ui.separator();
                item(ui, a, "Delete", "Del", Action::Delete);
            }
            if !edit_mode {
                item(ui, a, "Undo delete", "Ctrl+Z", Action::UndoDelete);
            }
            let mut on = confirm_delete;
            if ui.checkbox(&mut on, "Ask before deleting").changed() {
                a.push(Action::SetConfirmDelete(on));
            }
            ui.separator();
            item(ui, a, "Fullscreen", "F11", Action::ToggleFullscreen);
            item(ui, a, "Keyboard shortcuts", "F1", Action::ToggleHelp);
        });

        // ---- overlays
        let idle = now - self.last_activity;
        let pointer_in = ctx.input(|i| i.pointer.hover_pos()).is_some_and(|p| viewport.contains(p));
        let want_visible = !has_image || self.show_help || (idle < IDLE_HIDE_SECS && (pointer_in || !fullscreen));
        let mut alpha = ctx.animate_bool_with_time(Id::unique("controls-visible"), want_visible, 0.25);
        // Edge-hover chevrons
        if has_image && !self.edit_mode && alpha > 0.0 && let Some(hp) = ctx.input(|i| i.pointer.hover_pos()) {
            let x = (hp.x - viewport.left()) / viewport.width();
            let y = viewport.center().y;
            if x < EDGE_ZONE {
                icons::edge_chevron(ui.painter(), pos2(viewport.left() + 36.0, y), true, theme::fade(theme::GOLD, 0.7 * alpha));
            } else if x > 1.0 - EDGE_ZONE {
                icons::edge_chevron(ui.painter(), pos2(viewport.right() - 36.0, y), false, theme::fade(theme::GOLD, 0.7 * alpha));
            }
        }
        if self.show_info && has_image {
            self.draw_status(ui, viewport, alpha.max(0.0));
        }
        if alpha > 0.01 {
            if self.draw_bar(ui, viewport, alpha, fullscreen, &mut actions) {
                self.last_activity = now;
                alpha = 1.0;
            }
        } else if fullscreen {
            ctx.set_cursor_icon(CursorIcon::None);
        }
        let _ = alpha;
        if want_visible && has_image && !self.show_help {
            ctx.request_repaint_after(Duration::from_secs_f64((IDLE_HIDE_SECS - idle).max(0.05)));
        }

        // Drag-and-drop hint
        if ctx.input(|i| !i.raw.hovered_files.is_empty()) {
            let p = ui.painter();
            p.rect_filled(viewport, 0.0, Color32::from_black_alpha(120));
            p.rect_stroke(viewport.shrink(16.0), 12.0, Stroke::new(3.0, theme::GOLD), StrokeKind::Inside);
            p.text(viewport.center(), Align2::CENTER_CENTER, "Drop to open", FontId::proportional(26.0), theme::GOLD_BRIGHT);
        }

        if self.show_help {
            self.draw_help(ui, viewport);
            if response.clicked() {
                self.show_help = false;
                actions.retain(|a| !matches!(a, Action::Prev | Action::Next));
            }
        }

        self.draw_toast(ui, viewport, now);

        if self.edit_mode {
            let panel = Rect::from_min_max(pos2(full.right() - editor::PANEL_WIDTH, full.top()), full.max);
            ui.painter().rect_filled(panel, 0.0, theme::SURFACE);
            ui.painter().line_segment([panel.left_top(), panel.left_bottom()], Stroke::new(1.0, theme::GOLD_DEEP));
            let mut panel_ui = ui.new_child(egui::UiBuilder::new().max_rect(panel.shrink2(vec2(16.0, 14.0))));
            match self.editor.as_mut() {
                Some(ed) => {
                    let out = ed.panel(&mut panel_ui);
                    if out.save {
                        actions.push(Action::Save);
                    }
                    if out.save_as {
                        actions.push(Action::SaveAs);
                    }
                    if out.close {
                        actions.push(Action::ToggleEdit);
                    }
                }
                None => {
                    panel_ui.label(egui::RichText::new("Loading…").color(theme::MUTED));
                }
            }
        }

        if self.delete_prompt.is_some() {
            // The dialog is modal: drop anything the image area produced.
            actions.retain(|a| matches!(a, Action::ConfirmDelete | Action::CancelDelete));
            self.draw_delete_dialog(ui, viewport, &mut actions);
        }
        if self.confirm.is_some() {
            actions.retain(|a| matches!(a, Action::ConfirmYes | Action::ConfirmNo));
            self.draw_confirm(ui, full, &mut actions);
        }

        for a in actions {
            self.apply(a, &ctx, viewport);
        }

        // ---- window title
        let title = match self.current() {
            Some(p) => format!("{}  —  UniView", file_name(p)),
            None => "UniView".to_string(),
        };
        if title != self.title {
            ctx.send_viewport_cmd(ViewportCommand::Title(title.clone()));
            self.title = title;
        }
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        theme::CANVAS.to_normalized_gamma_f32()
    }
}

fn render_logo(size: u32) -> ColorImage {
    use resvg::{tiny_skia, usvg};
    let svg = include_bytes!("../assets/logo/uniview-icon.svg");
    let tree = usvg::Tree::from_data(svg, &usvg::Options::default()).expect("logo");
    let mut pixmap = tiny_skia::Pixmap::new(size, size).expect("pixmap");
    let scale = size as f32 / tree.size().width();
    resvg::render(&tree, tiny_skia::Transform::from_scale(scale, scale), &mut pixmap.as_mut());
    ColorImage::from_rgba_premultiplied([size as usize, size as usize], pixmap.data())
}

fn human_size(bytes: u64) -> String {
    let b = bytes as f64;
    if b >= 1024.0 * 1024.0 * 1024.0 {
        format!("{:.2} GB", b / (1024.0 * 1024.0 * 1024.0))
    } else if b >= 1024.0 * 1024.0 {
        format!("{:.1} MB", b / (1024.0 * 1024.0))
    } else if b >= 1024.0 {
        format!("{:.0} KB", b / 1024.0)
    } else {
        format!("{bytes} B")
    }
}

fn show_in_explorer(path: &Path) {
    use std::os::windows::process::CommandExt;
    let _ = std::process::Command::new("explorer")
        .raw_arg(format!("/select,\"{}\"", path.display()))
        .spawn();
}
