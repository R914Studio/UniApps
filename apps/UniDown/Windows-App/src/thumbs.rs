//! Loads preview pictures in the background and hands them to the UI.

use crate::http;
use crate::model::Headers;
use eframe::egui;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};

const MAX_SIDE: u32 = 480;
const WORKERS: usize = 4;

pub struct Job {
    /// Which result the picture belongs to, so stale ones can be dropped.
    pub generation: u64,
    pub index: usize,
    pub url: String,
    pub headers: Headers,
}

pub struct Loaded {
    pub generation: u64,
    pub index: usize,
    /// `None` when the picture couldn't be loaded.
    pub image: Option<egui::ColorImage>,
}

pub struct Thumbs {
    jobs: Sender<Job>,
    pub done: Receiver<Loaded>,
}

impl Thumbs {
    pub fn new(ctx: egui::Context) -> Self {
        let (jobs, job_rx) = channel::<Job>();
        let (done_tx, done) = channel::<Loaded>();
        let job_rx = Arc::new(Mutex::new(job_rx));
        for _ in 0..WORKERS {
            let (rx, tx, ctx) = (job_rx.clone(), done_tx.clone(), ctx.clone());
            std::thread::spawn(move || loop {
                let job = match rx.lock().unwrap().recv() {
                    Ok(job) => job,
                    Err(_) => return,
                };
                let image = load(&job.url, &job.headers);
                if tx.send(Loaded { generation: job.generation, index: job.index, image }).is_err() {
                    return;
                }
                ctx.request_repaint();
            });
        }
        Thumbs { jobs, done }
    }

    pub fn request(&self, job: Job) {
        let _ = self.jobs.send(job);
    }
}

fn load(url: &str, headers: &Headers) -> Option<egui::ColorImage> {
    let bytes = http::get_bytes(url, headers, 25 << 20).ok()?;
    let img = image::load_from_memory(&bytes).ok()?;
    let img = if img.width() > MAX_SIDE || img.height() > MAX_SIDE { img.thumbnail(MAX_SIDE, MAX_SIDE) } else { img };
    let rgba = img.to_rgba8();
    Some(egui::ColorImage::from_rgba_unmultiplied([rgba.width() as usize, rgba.height() as usize], rgba.as_raw()))
}
