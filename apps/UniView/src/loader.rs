//! Background decoding: a few worker threads take paths from a priority list
//! (current image first, then neighbours) and send decoded images back.

use std::{
    collections::HashSet,
    path::PathBuf,
    sync::{
        Arc, Condvar, Mutex,
        mpsc::{Receiver, Sender, channel},
    },
    thread,
};

use eframe::egui;

use crate::decode::{self, Decoded};

pub type LoadResult = (PathBuf, Result<Arc<Decoded>, String>);

struct State {
    queue: Vec<PathBuf>,
    in_flight: HashSet<PathBuf>,
    max_side: u32,
    shutdown: bool,
}

pub struct Loader {
    shared: Arc<(Mutex<State>, Condvar)>,
    rx: Receiver<LoadResult>,
}

impl Loader {
    pub fn new(ctx: egui::Context) -> Self {
        let shared = Arc::new((
            Mutex::new(State {
                queue: Vec::new(),
                in_flight: HashSet::new(),
                max_side: 8192,
                shutdown: false,
            }),
            Condvar::new(),
        ));
        let (tx, rx) = channel();
        let workers = thread::available_parallelism().map_or(2, |n| n.get().clamp(2, 3));
        for i in 0..workers {
            let shared = shared.clone();
            let tx: Sender<LoadResult> = tx.clone();
            let ctx = ctx.clone();
            thread::Builder::new()
                .name(format!("decoder-{i}"))
                .spawn(move || worker(shared, tx, ctx))
                .expect("spawn decoder thread");
        }
        Self { shared, rx }
    }

    pub fn set_max_side(&self, max_side: u32) {
        self.shared.0.lock().unwrap().max_side = max_side;
    }

    /// Replace the queue with `wanted`, in priority order. Paths already being
    /// decoded are skipped.
    pub fn set_wanted(&self, wanted: Vec<PathBuf>) {
        let (lock, cvar) = &*self.shared;
        let mut s = lock.lock().unwrap();
        s.queue = wanted.into_iter().filter(|p| !s.in_flight.contains(p)).collect();
        cvar.notify_all();
    }

    pub fn try_recv(&self) -> Option<LoadResult> {
        self.rx.try_recv().ok()
    }
}

impl Drop for Loader {
    fn drop(&mut self) {
        let (lock, cvar) = &*self.shared;
        lock.lock().unwrap().shutdown = true;
        cvar.notify_all();
    }
}

fn worker(shared: Arc<(Mutex<State>, Condvar)>, tx: Sender<LoadResult>, ctx: egui::Context) {
    let (lock, cvar) = &*shared;
    loop {
        let (path, max_side) = {
            let mut s = lock.lock().unwrap();
            while s.queue.is_empty() && !s.shutdown {
                s = cvar.wait(s).unwrap();
            }
            if s.shutdown {
                return;
            }
            let path = s.queue.remove(0);
            s.in_flight.insert(path.clone());
            (path, s.max_side)
        };
        let result = decode::decode(&path, max_side).map(Arc::new);
        lock.lock().unwrap().in_flight.remove(&path);
        if tx.send((path, result)).is_err() {
            return;
        }
        ctx.request_repaint();
    }
}
