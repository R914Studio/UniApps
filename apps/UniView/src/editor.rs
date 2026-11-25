//! Editing a photo: the panel on the right (crop & rotate, light, colour,
//! curves, detail), the crop frame over the picture, and the preview, which
//! is worked out on a background thread from a smaller copy so every change
//! shows at once. Nothing is written to disk here (see edit::save).

use std::{
    path::PathBuf,
    sync::{
        Arc,
        mpsc::{Receiver, Sender, channel},
    },
    thread,
};

use eframe::egui::{
    self, Align2, Color32, ColorImage, CursorIcon, FontId, Id, Pos2, Rect, Sense, Stroke, StrokeKind, TextureFilter,
    TextureHandle, TextureOptions, TextureWrapMode, Vec2, pos2, vec2,
};
use image::RgbaImage;

use crate::{
    edit::{self, Curve, Edits},
    theme,
};

/// Width of the edit panel, in points.
pub const PANEL_WIDTH: f32 = 340.0;
/// The preview is worked out from a copy at most this many pixels long.
const PREVIEW_SIDE: usize = 2560;
const LINEAR: TextureOptions = TextureOptions {
    magnification: TextureFilter::Linear,
    minification: TextureFilter::Linear,
    wrap_mode: TextureWrapMode::ClampToEdge,
    mipmap_mode: None,
};

struct Job {
    generation: u64,
    src: Arc<RgbaImage>,
    edits: Edits,
    crop: bool,
}

struct Done {
    generation: u64,
    image: ColorImage,
    hist: Vec<f32>,
}

/// The preview thread: always works on the newest request only.
fn spawn_worker(ctx: egui::Context) -> (Sender<Job>, Receiver<Done>) {
    let (jobs_tx, jobs) = channel::<Job>();
    let (done_tx, done) = channel();
    thread::Builder::new()
        .name("edit-preview".into())
        .spawn(move || {
            while let Ok(mut job) = jobs.recv() {
                while let Ok(newer) = jobs.try_recv() {
                    job = newer;
                }
                let out = edit::render(&job.src, &job.edits, job.crop);
                let hist = edit::histogram(&out);
                let image = ColorImage::from_rgba_unmultiplied([out.width() as usize, out.height() as usize], out.as_raw());
                if done_tx.send(Done { generation: job.generation, image, hist }).is_err() {
                    return;
                }
                ctx.request_repaint();
            }
        })
        .expect("spawn preview thread");
    (jobs_tx, done)
}

#[derive(Clone, Copy, PartialEq)]
enum Aspect {
    Free,
    Original,
    Ratio(f32, f32),
}

const ASPECTS: [(&str, Aspect); 7] = [
    ("Free", Aspect::Free),
    ("Original", Aspect::Original),
    ("1:1", Aspect::Ratio(1.0, 1.0)),
    ("4:3", Aspect::Ratio(4.0, 3.0)),
    ("3:2", Aspect::Ratio(3.0, 2.0)),
    ("16:9", Aspect::Ratio(16.0, 9.0)),
    ("9:16", Aspect::Ratio(9.0, 16.0)),
];

/// Which part of the crop frame is being dragged.
#[derive(Clone, Copy, PartialEq)]
enum Grip {
    Move,
    Left,
    Right,
    Top,
    Bottom,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

/// What the panel asks the window to do.
#[derive(Default)]
pub struct PanelOut {
    pub save: bool,
    pub save_as: bool,
    pub close: bool,
}

pub struct Editor {
    pub path: PathBuf,
    pub edits: Edits,
    history: Vec<Edits>,
    pos: usize,
    src: Arc<RgbaImage>,
    original: TextureHandle,
    preview: Option<TextureHandle>,
    hist: Vec<f32>,
    jobs: Sender<Job>,
    done: Receiver<Done>,
    generation: u64,
    sent: Option<(Edits, bool)>,
    /// The crop frame is shown (the picture uncropped under it).
    pub cropping: bool,
    crop_before: Option<[f32; 4]>,
    aspect: Aspect,
    crop_drag: Option<(Grip, [f32; 4], Pos2)>,
    curve_channel: usize,
    curve_drag: Option<(usize, bool)>,
    /// Showing the original ("before") instead of the edit.
    pub compare: bool,
}

impl Editor {
    /// `levels` is the decoded picture (largest first); `turns` and `flip`
    /// carry over how it was being viewed.
    pub fn new(ctx: &egui::Context, path: PathBuf, levels: &[Arc<ColorImage>], turns: u8, flip: bool) -> Self {
        let level = levels.iter().find(|l| l.size[0].max(l.size[1]) <= PREVIEW_SIDE).unwrap_or_else(|| levels.last().unwrap());
        let [w, h] = level.size;
        let bytes: Vec<u8> = level.pixels.iter().flat_map(|c| c.to_srgba_unmultiplied()).collect();
        let src = Arc::new(RgbaImage::from_raw(w as u32, h as u32, bytes).expect("pixels"));
        let original = ctx.load_texture("edit-original", (**level).clone(), LINEAR);
        let (jobs, done) = spawn_worker(ctx.clone());
        let edits = Edits { quarter_turns: turns % 4, flip_h: flip, ..Default::default() };
        Self {
            path,
            history: vec![edits.clone()],
            edits,
            pos: 0,
            src,
            original,
            preview: None,
            hist: Vec::new(),
            jobs,
            done,
            generation: 0,
            sent: None,
            cropping: false,
            crop_before: None,
            aspect: Aspect::Free,
            crop_drag: None,
            curve_channel: 0,
            curve_drag: None,
            compare: false,
        }
    }

    /// There's something that would be lost.
    pub fn changed(&self) -> bool {
        !self.edits.is_identity()
    }

    pub fn undo(&mut self) {
        if self.pos > 0 {
            self.pos -= 1;
            self.edits = self.history[self.pos].clone();
        }
    }

    pub fn redo(&mut self) {
        if self.pos + 1 < self.history.len() {
            self.pos += 1;
            self.edits = self.history[self.pos].clone();
        }
    }

    pub fn turn(&mut self, clockwise: bool) {
        self.edits.quarter_turns = (self.edits.quarter_turns + if clockwise { 1 } else { 3 }) % 4;
        // The crop was on the old orientation.
        if let Some([l, t, r, b]) = self.edits.crop {
            self.edits.crop = Some(if clockwise { [1.0 - b, l, 1.0 - t, r] } else { [t, 1.0 - r, b, 1.0 - l] });
        }
    }

    pub fn flip(&mut self) {
        self.edits.flip_h = !self.edits.flip_h;
        if let Some([l, t, r, b]) = self.edits.crop {
            self.edits.crop = Some([1.0 - r, t, 1.0 - l, b]);
        }
    }

    pub fn start_crop(&mut self) {
        if !self.cropping {
            self.cropping = true;
            self.crop_before = self.edits.crop;
        }
    }

    pub fn finish_crop(&mut self) {
        self.cropping = false;
        if self.edits.crop.is_some_and(|c| c == [0.0, 0.0, 1.0, 1.0]) {
            self.edits.crop = None;
        }
    }

    pub fn cancel_crop(&mut self) {
        self.cropping = false;
        self.edits.crop = self.crop_before;
    }

    /// Takes in finished previews and asks for a new one when something
    /// changed; remembers settled changes for Undo.
    pub fn update(&mut self, ctx: &egui::Context) {
        while let Ok(done) = self.done.try_recv() {
            if done.generation == self.generation {
                match &mut self.preview {
                    Some(t) => t.set(done.image, LINEAR),
                    None => self.preview = Some(ctx.load_texture("edit-preview", done.image, LINEAR)),
                }
                self.hist = done.hist;
            }
        }
        let want = (self.edits.clone(), !self.cropping);
        if self.sent.as_ref() != Some(&want) {
            self.generation += 1;
            let _ = self.jobs.send(Job { generation: self.generation, src: self.src.clone(), edits: want.0.clone(), crop: want.1 });
            self.sent = Some(want);
        }
        if !ctx.input(|i| i.pointer.any_down()) && self.history[self.pos] != self.edits {
            self.history.truncate(self.pos + 1);
            self.history.push(self.edits.clone());
            self.pos += 1;
        }
    }

    // ---------------------------------------------------------------- picture

    /// Draws the picture (or the original while comparing) fitted into
    /// `area`, with the crop frame on top while cropping.
    pub fn draw_picture(&mut self, ui: &mut egui::Ui, area: Rect) {
        let area = area.shrink(24.0);
        let (tex, size) = match (&self.preview, self.compare) {
            (Some(t), false) => (t.id(), t.size_vec2()),
            _ => (self.original.id(), self.original.size_vec2()),
        };
        let scale = (area.width() / size.x).min(area.height() / size.y).min(4.0);
        let rect = Rect::from_center_size(area.center(), size * scale);
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        ui.painter().image(tex, rect, uv, Color32::WHITE);
        if self.compare {
            let label = Rect::from_min_size(rect.left_top() + vec2(12.0, 12.0), vec2(74.0, 26.0));
            ui.painter().rect_filled(label, 6.0, Color32::from_black_alpha(170));
            ui.painter().text(label.center(), Align2::CENTER_CENTER, "Before", FontId::proportional(14.0), theme::TEXT);
        } else if self.cropping && self.preview.is_some() {
            self.crop_frame(ui, rect);
        }
    }

    fn crop_frame(&mut self, ui: &mut egui::Ui, img: Rect) {
        let c = self.edits.crop.unwrap_or([0.0, 0.0, 1.0, 1.0]);
        let to_screen = |c: [f32; 4]| Rect::from_min_max(img.lerp_inside(vec2(c[0], c[1])), img.lerp_inside(vec2(c[2], c[3])));
        let frame = to_screen(c);
        let p = ui.painter();
        let shade = Color32::from_black_alpha(150);
        for r in [
            Rect::from_min_max(img.min, pos2(img.right(), frame.top())),
            Rect::from_min_max(pos2(img.left(), frame.bottom()), img.max),
            Rect::from_min_max(pos2(img.left(), frame.top()), pos2(frame.left(), frame.bottom())),
            Rect::from_min_max(pos2(frame.right(), frame.top()), pos2(img.right(), frame.bottom())),
        ] {
            p.rect_filled(r, 0.0, shade);
        }
        let thirds = Stroke::new(1.0, Color32::from_white_alpha(70));
        for k in 1..3 {
            let f = k as f32 / 3.0;
            let x = frame.left() + frame.width() * f;
            let y = frame.top() + frame.height() * f;
            p.line_segment([pos2(x, frame.top()), pos2(x, frame.bottom())], thirds);
            p.line_segment([pos2(frame.left(), y), pos2(frame.right(), y)], thirds);
        }
        p.rect_stroke(frame, 0.0, Stroke::new(1.5, theme::GOLD), StrokeKind::Middle);
        let corner = Stroke::new(4.0, theme::GOLD_BRIGHT);
        let l = 18.0_f32.min(frame.width() / 3.0).min(frame.height() / 3.0);
        for (pt, dx, dy) in [
            (frame.left_top(), 1.0, 1.0),
            (frame.right_top(), -1.0, 1.0),
            (frame.left_bottom(), 1.0, -1.0),
            (frame.right_bottom(), -1.0, -1.0),
        ] {
            p.add(egui::Shape::line(vec![pt + vec2(dx * l, 0.0), pt, pt + vec2(0.0, dy * l)], corner));
        }

        let resp = ui.interact(img.expand(16.0), Id::unique("crop-frame"), Sense::drag());
        let pointer = resp.hover_pos().or(resp.interact_pointer_pos());
        let grip_at = |pos: Pos2| -> Option<Grip> {
            let near = |a: f32, b: f32| (a - b).abs() < 14.0;
            let (l, r, t, b) = (near(pos.x, frame.left()), near(pos.x, frame.right()), near(pos.y, frame.top()), near(pos.y, frame.bottom()));
            let inside_x = pos.x > frame.left() - 14.0 && pos.x < frame.right() + 14.0;
            let inside_y = pos.y > frame.top() - 14.0 && pos.y < frame.bottom() + 14.0;
            Some(match (l, r, t, b) {
                (true, _, true, _) => Grip::TopLeft,
                (_, true, true, _) => Grip::TopRight,
                (true, _, _, true) => Grip::BottomLeft,
                (_, true, _, true) => Grip::BottomRight,
                (true, ..) if inside_y => Grip::Left,
                (_, true, ..) if inside_y => Grip::Right,
                (_, _, true, _) if inside_x => Grip::Top,
                (_, _, _, true) if inside_x => Grip::Bottom,
                _ if frame.contains(pos) => Grip::Move,
                _ => return None,
            })
        };
        let grip = self.crop_drag.map(|d| d.0).or_else(|| pointer.and_then(grip_at));
        if let Some(g) = grip {
            ui.ctx().set_cursor_icon(match g {
                Grip::Move => if self.crop_drag.is_some() { CursorIcon::Grabbing } else { CursorIcon::Grab },
                Grip::Left | Grip::Right => CursorIcon::ResizeHorizontal,
                Grip::Top | Grip::Bottom => CursorIcon::ResizeVertical,
                Grip::TopLeft | Grip::BottomRight => CursorIcon::ResizeNwSe,
                Grip::TopRight | Grip::BottomLeft => CursorIcon::ResizeNeSw,
            });
        }
        if resp.drag_started()
            && let Some(pos) = resp.interact_pointer_pos()
            && let Some(g) = grip_at(pos)
        {
            self.crop_drag = Some((g, c, pos));
        }
        if resp.dragged()
            && let (Some((g, start, from)), Some(pos)) = (self.crop_drag, resp.interact_pointer_pos())
        {
            let d = (pos - from) / img.size();
            let ratio = self.ratio(img.size());
            self.edits.crop = Some(drag_crop(start, g, d, ratio));
        }
        if resp.drag_stopped() {
            self.crop_drag = None;
        }
    }

    /// The crop's width / height in fractions of the picture, if fixed.
    fn ratio(&self, img: Vec2) -> Option<f32> {
        let px = match self.aspect {
            Aspect::Free => return None,
            // The picture's own shape: the whole width by the whole height.
            Aspect::Original => return Some(1.0),
            Aspect::Ratio(a, b) => a / b,
        };
        Some(px * img.y / img.x)
    }

    fn set_aspect(&mut self, aspect: Aspect) {
        self.aspect = aspect;
        let size = self.preview.as_ref().map_or(Vec2::splat(1.0), |t| t.size_vec2());
        if let Some(r) = self.ratio(size) {
            // The biggest frame of that shape, centred on the current one.
            let c = self.edits.crop.unwrap_or([0.0, 0.0, 1.0, 1.0]);
            let (cx, cy) = ((c[0] + c[2]) / 2.0, (c[1] + c[3]) / 2.0);
            let (w, h) = if r >= 1.0 { (1.0, 1.0 / r) } else { (r, 1.0) };
            let (w, h) = if h > 1.0 { (w / h, 1.0) } else if w > 1.0 { (1.0, h / w) } else { (w, h) };
            let l = (cx - w / 2.0).clamp(0.0, 1.0 - w);
            let t = (cy - h / 2.0).clamp(0.0, 1.0 - h);
            self.edits.crop = Some([l, t, l + w, t + h]);
        }
    }

    // ---------------------------------------------------------------- panel

    pub fn panel(&mut self, ui: &mut egui::Ui) -> PanelOut {
        let mut out = PanelOut::default();
        ui.spacing_mut().item_spacing = vec2(8.0, 6.0);
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Edit").size(20.0).color(theme::GOLD));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if small_button(ui, "Close", true).on_hover_text("Close the editor  (Esc)").clicked() {
                    out.close = true;
                }
                if small_button(ui, "Redo", self.pos + 1 < self.history.len()).on_hover_text("Ctrl+Y").clicked() {
                    self.redo();
                }
                if small_button(ui, "Undo", self.pos > 0).on_hover_text("Ctrl+Z").clicked() {
                    self.undo();
                }
            });
        });
        ui.horizontal(|ui| {
            let hold = small_button(ui, "Hold to compare", true).on_hover_text("Shows the original while held (or hold \\)");
            self.compare = hold.is_pointer_button_down_on() || ui.input(|i| i.key_down(egui::Key::Backslash));
            if small_button(ui, "Reset all", self.changed()).clicked() {
                self.edits = Edits::default();
                self.cropping = false;
            }
        });
        ui.add_space(4.0);

        egui::ScrollArea::vertical().auto_shrink([false, false]).max_height(ui.available_height() - 96.0).show(ui, |ui| {
            ui.set_width(PANEL_WIDTH - 32.0);
            section(ui, "Crop & rotate", |ui| self.crop_section(ui));
            section(ui, "Light", |ui| {
                let e = &mut self.edits;
                slider(ui, "Exposure", &mut e.exposure, -100.0..=100.0);
                slider(ui, "Brightness", &mut e.brightness, -100.0..=100.0);
                slider(ui, "Contrast", &mut e.contrast, -100.0..=100.0);
                slider(ui, "Highlights", &mut e.highlights, -100.0..=100.0);
                slider(ui, "Shadows", &mut e.shadows, -100.0..=100.0);
                slider(ui, "Whites", &mut e.whites, -100.0..=100.0);
                slider(ui, "Blacks", &mut e.blacks, -100.0..=100.0);
            });
            section(ui, "Colour", |ui| {
                let e = &mut self.edits;
                slider(ui, "Temperature", &mut e.temperature, -100.0..=100.0);
                slider(ui, "Tint", &mut e.tint, -100.0..=100.0);
                slider(ui, "Vibrance", &mut e.vibrance, -100.0..=100.0);
                slider(ui, "Saturation", &mut e.saturation, -100.0..=100.0);
            });
            section(ui, "Curves", |ui| self.curves(ui));
            section(ui, "Detail", |ui| {
                let e = &mut self.edits;
                slider(ui, "Sharpness", &mut e.sharpness, 0.0..=100.0);
                slider(ui, "Clarity", &mut e.clarity, -100.0..=100.0);
                slider(ui, "Vignette", &mut e.vignette, -100.0..=100.0);
            });
            ui.label(egui::RichText::new("Double-click a slider's name to reset it.").size(12.0).color(theme::MUTED));
        });

        ui.add_space(8.0);
        ui.separator();
        ui.horizontal(|ui| {
            let can_save = self.changed() && edit::can_write(&self.path);
            if wide_button(ui, "Save", can_save, true).on_hover_text("Replace the original  (Ctrl+S)").clicked() {
                out.save = true;
            }
            if wide_button(ui, "Save as…", true, false).on_hover_text("Save as a new file  (Ctrl+Shift+S)").clicked() {
                out.save_as = true;
            }
        });
        ui.label(egui::RichText::new("Nothing is saved until you choose Save.").size(12.0).color(theme::MUTED));
        out
    }

    fn crop_section(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            if small_button(ui, if self.cropping { "Cropping…" } else { "Crop" }, true).clicked() {
                if self.cropping { self.finish_crop() } else { self.start_crop() }
            }
            if small_button(ui, "Rotate left", true).on_hover_text("Shift+R").clicked() {
                self.turn(false);
            }
            if small_button(ui, "Rotate right", true).on_hover_text("R").clicked() {
                self.turn(true);
            }
            if small_button(ui, "Flip ↔", true).on_hover_text("H").clicked() {
                self.flip();
            }
            if small_button(ui, "Flip ↕", true).clicked() {
                self.edits.flip_v = !self.edits.flip_v;
                if let Some([l, t, r, b]) = self.edits.crop {
                    self.edits.crop = Some([l, 1.0 - b, r, 1.0 - t]);
                }
            }
        });
        if self.cropping {
            ui.label(egui::RichText::new("Drag the frame's corners or edges, or move it.").size(12.5).color(theme::MUTED));
            ui.horizontal_wrapped(|ui| {
                for (label, a) in ASPECTS {
                    if chip(ui, label, self.aspect == a).clicked() {
                        self.set_aspect(a);
                    }
                }
            });
            ui.horizontal(|ui| {
                if wide_button(ui, "Done", true, true).on_hover_text("Enter").clicked() {
                    self.finish_crop();
                }
                if small_button(ui, "Cancel", true).on_hover_text("Esc").clicked() {
                    self.cancel_crop();
                }
                if small_button(ui, "No crop", self.edits.crop.is_some()).clicked() {
                    self.edits.crop = None;
                    self.aspect = Aspect::Free;
                }
            });
        }
        slider(ui, "Straighten", &mut self.edits.straighten, -45.0..=45.0);
    }

    fn curves(&mut self, ui: &mut egui::Ui) {
        const CHANNELS: [(&str, Color32); 4] = [
            ("RGB", theme::TEXT),
            ("Red", Color32::from_rgb(0xE0, 0x5A, 0x4A)),
            ("Green", Color32::from_rgb(0x5C, 0xC0, 0x6A)),
            ("Blue", Color32::from_rgb(0x5A, 0x8C, 0xE8)),
        ];
        ui.horizontal(|ui| {
            for (k, (label, _)) in CHANNELS.iter().enumerate() {
                if chip(ui, label, self.curve_channel == k).clicked() {
                    self.curve_channel = k;
                }
            }
            let ch = self.curve_channel;
            if small_button(ui, "Reset", !self.edits.curves[ch].is_identity()).clicked() {
                self.edits.curves[ch] = Curve::default();
            }
        });
        let ch = self.curve_channel;
        let color = CHANNELS[ch].1;
        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 230.0), Sense::click_and_drag());
        let p = ui.painter();
        p.rect_filled(rect, 4.0, theme::CANVAS);
        let grid = Stroke::new(1.0, Color32::from_white_alpha(18));
        for k in 1..4 {
            let f = k as f32 / 4.0;
            p.line_segment([pos2(rect.left() + rect.width() * f, rect.top()), pos2(rect.left() + rect.width() * f, rect.bottom())], grid);
            p.line_segment([pos2(rect.left(), rect.top() + rect.height() * f), pos2(rect.right(), rect.top() + rect.height() * f)], grid);
        }
        if self.hist.len() == 256 {
            let bar = rect.width() / 256.0;
            for (i, h) in self.hist.iter().enumerate() {
                let x = rect.left() + i as f32 * bar;
                p.rect_filled(Rect::from_min_max(pos2(x, rect.bottom() - h * rect.height() * 0.9), pos2(x + bar + 0.5, rect.bottom())), 0.0, Color32::from_white_alpha(22));
            }
        }
        p.line_segment([rect.left_bottom(), rect.right_top()], Stroke::new(1.0, Color32::from_white_alpha(30)));
        let to_screen = |q: [f32; 2]| pos2(rect.left() + q[0] * rect.width(), rect.bottom() - q[1] * rect.height());
        let from_screen = |s: Pos2| [((s.x - rect.left()) / rect.width()).clamp(0.0, 1.0), ((rect.bottom() - s.y) / rect.height()).clamp(0.0, 1.0)];
        let table = self.edits.curves[ch].table();
        let line: Vec<Pos2> = table.iter().enumerate().map(|(i, y)| to_screen([i as f32 / 255.0, *y])).collect();
        p.add(egui::Shape::line(line, Stroke::new(2.0, color)));
        for q in &self.edits.curves[ch].0 {
            p.circle(to_screen(*q), 5.0, theme::SURFACE, Stroke::new(2.0, color));
        }

        let points = &mut self.edits.curves[ch].0;
        let nearest = |pts: &Vec<[f32; 2]>, s: Pos2| {
            pts.iter().enumerate().map(|(i, q)| (i, to_screen(*q).distance(s))).filter(|(_, d)| *d < 14.0).min_by(|a, b| a.1.total_cmp(&b.1)).map(|(i, _)| i)
        };
        if resp.double_clicked()
            && let Some(pos) = resp.interact_pointer_pos()
            && let Some(i) = nearest(points, pos)
            && i != 0
            && i != points.len() - 1
        {
            points.remove(i);
        }
        if resp.drag_started()
            && let Some(pos) = resp.interact_pointer_pos()
        {
            let i = nearest(points, pos).unwrap_or_else(|| {
                let q = from_screen(pos);
                let i = points.iter().position(|p| p[0] > q[0]).unwrap_or(points.len() - 1).max(1);
                points.insert(i, q);
                i
            });
            self.curve_drag = Some((i, false));
        }
        if resp.dragged()
            && let (Some((i, _)), Some(pos)) = (self.curve_drag, resp.interact_pointer_pos())
        {
            let n = points.len();
            let mut q = from_screen(pos);
            if i == 0 {
                q[0] = 0.0;
            } else if i == n - 1 {
                q[0] = 1.0;
            } else {
                q[0] = q[0].clamp(points[i - 1][0] + 0.01, points[i + 1][0] - 0.01);
            }
            points[i] = q;
            // Dragged well off the box: let go to remove it.
            let off = pos.y < rect.top() - 30.0 || pos.y > rect.bottom() + 30.0;
            self.curve_drag = Some((i, off && i != 0 && i != n - 1));
        }
        if resp.drag_stopped() {
            if let Some((i, true)) = self.curve_drag {
                points.remove(i);
            }
            self.curve_drag = None;
        }
        resp.on_hover_text("Drag to add or move a point. Double-click a point (or drag it out of the box) to remove it.");
    }
}

/// New crop after dragging grip `g` by `d` (fractions of the picture),
/// keeping width / height at `ratio` if set.
fn drag_crop(start: [f32; 4], g: Grip, d: Vec2, ratio: Option<f32>) -> [f32; 4] {
    const MIN: f32 = 0.04;
    let [mut l, mut t, mut r, mut b] = start;
    match g {
        Grip::Move => {
            let (w, h) = (r - l, b - t);
            l = (l + d.x).clamp(0.0, 1.0 - w);
            t = (t + d.y).clamp(0.0, 1.0 - h);
            return [l, t, l + w, t + h];
        }
        Grip::Left | Grip::TopLeft | Grip::BottomLeft => l = (l + d.x).clamp(0.0, r - MIN),
        Grip::Right | Grip::TopRight | Grip::BottomRight => r = (r + d.x).clamp(l + MIN, 1.0),
        _ => {}
    }
    match g {
        Grip::Top | Grip::TopLeft | Grip::TopRight => t = (t + d.y).clamp(0.0, b - MIN),
        Grip::Bottom | Grip::BottomLeft | Grip::BottomRight => b = (b + d.y).clamp(t + MIN, 1.0),
        _ => {}
    }
    let Some(ratio) = ratio else { return [l, t, r, b] };
    // Keep the shape: the dragged side leads, the other follows (anchored
    // at the opposite side or corner, centred for edge grips).
    let (mut w, mut h) = (r - l, b - t);
    match g {
        Grip::Top | Grip::Bottom => w = h * ratio,
        _ => h = w / ratio,
    }
    // Too big for the picture: shrink until it fits.
    let fit = (1.0 / w).min(1.0 / h).min(1.0);
    w *= fit;
    h *= fit;
    let (cx, cy) = ((l + r) / 2.0, (t + b) / 2.0);
    let (l, r) = match g {
        Grip::Left | Grip::TopLeft | Grip::BottomLeft => (start[2] - w, start[2]),
        Grip::Right | Grip::TopRight | Grip::BottomRight => (start[0], start[0] + w),
        _ => (cx - w / 2.0, cx + w / 2.0),
    };
    let (t, b) = match g {
        Grip::Top | Grip::TopLeft | Grip::TopRight => (start[3] - h, start[3]),
        Grip::Bottom | Grip::BottomLeft | Grip::BottomRight => (start[1], start[1] + h),
        _ => (cy - h / 2.0, cy + h / 2.0),
    };
    // Slide back inside the picture.
    let (dx, dy) = ((-l).max(0.0) - (r - 1.0).max(0.0), (-t).max(0.0) - (b - 1.0).max(0.0));
    [l + dx, t + dy, r + dx, b + dy]
}

fn section(ui: &mut egui::Ui, title: &str, body: impl FnOnce(&mut egui::Ui)) {
    egui::CollapsingHeader::new(egui::RichText::new(title).size(15.0).color(theme::GOLD_BRIGHT))
        .default_open(true)
        .show(ui, body);
    ui.add_space(4.0);
}

/// A named slider; double-click the name to put it back to 0.
fn slider(ui: &mut egui::Ui, label: &str, value: &mut f32, range: std::ops::RangeInclusive<f32>) {
    ui.horizontal(|ui| {
        let (r, resp) = ui.allocate_exact_size(vec2(88.0, 22.0), Sense::click());
        let color = if *value != 0.0 { theme::GOLD_BRIGHT } else { theme::TEXT };
        ui.painter().text(r.left_center(), Align2::LEFT_CENTER, label, FontId::proportional(14.0), color);
        if resp.on_hover_text("Double-click to reset").double_clicked() {
            *value = 0.0;
        }
        ui.spacing_mut().slider_width = 150.0;
        ui.add(egui::Slider::new(value, range).show_value(false));
        let shown = if value.round() == 0.0 { "0".to_string() } else { format!("{:+.0}", value) };
        ui.label(egui::RichText::new(shown).size(12.5).color(theme::MUTED));
    });
}

fn small_button(ui: &mut egui::Ui, label: &str, enabled: bool) -> egui::Response {
    ui.add_enabled(enabled, egui::Button::new(egui::RichText::new(label).size(13.0)).min_size(vec2(0.0, 26.0)))
}

fn wide_button(ui: &mut egui::Ui, label: &str, enabled: bool, primary: bool) -> egui::Response {
    let text = egui::RichText::new(label).size(14.0).color(if primary && enabled { theme::GOLD_BRIGHT } else { theme::TEXT });
    let mut b = egui::Button::new(text).min_size(vec2(140.0, 32.0));
    if primary && enabled {
        b = b.stroke(Stroke::new(1.5, theme::GOLD));
    }
    ui.add_enabled(enabled, b)
}

fn chip(ui: &mut egui::Ui, label: &str, on: bool) -> egui::Response {
    let text = egui::RichText::new(label).size(12.5).color(if on { theme::CANVAS } else { theme::TEXT });
    let mut b = egui::Button::new(text).min_size(vec2(0.0, 24.0)).corner_radius(12.0);
    if on {
        b = b.fill(theme::GOLD);
    }
    ui.add(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crop_corners_keep_the_ratio_and_stay_inside() {
        let start = [0.1, 0.1, 0.9, 0.9];
        let c = drag_crop(start, Grip::BottomRight, vec2(0.3, 0.0), Some(2.0));
        assert!(((c[2] - c[0]) / (c[3] - c[1]) - 2.0).abs() < 1e-3, "{c:?}");
        assert!(c.iter().all(|v| (0.0..=1.0).contains(v)), "{c:?}");
        let free = drag_crop(start, Grip::Left, vec2(-0.5, 0.0), None);
        assert_eq!(free[0], 0.0);
        let moved = drag_crop([0.0, 0.0, 0.5, 0.5], Grip::Move, vec2(0.9, 0.9), None);
        assert_eq!(moved, [0.5, 0.5, 1.0, 1.0]);
    }
}
