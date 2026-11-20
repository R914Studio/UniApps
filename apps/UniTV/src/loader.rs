//! Loads things by key on a few background threads (posters, movie and
//! series details). The newest requests go first, so what is on screen
//! after scrolling loads before what scrolled past.

use eframe::egui;
use std::collections::HashMap;
use std::hash::Hash;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Condvar, Mutex};

pub enum Slot<V> {
    Pending,
    Ready(V),
    Failed,
}

struct Queue<K> {
    keys: Mutex<Vec<K>>,
    wake: Condvar,
    closed: AtomicBool,
}

pub struct Loader<K, V> {
    queue: Arc<Queue<K>>,
    results: Receiver<(K, Result<V, String>)>,
    slots: HashMap<K, Slot<V>>,
    /// Waiting requests beyond this are forgotten (oldest first).
    max_waiting: usize,
}

impl<K, V> Loader<K, V>
where
    K: Clone + Eq + Hash + Send + 'static,
    V: Send + 'static,
{
    pub fn new<F>(ctx: &egui::Context, workers: usize, max_waiting: usize, job: F) -> Self
    where
        F: Fn(&K) -> Result<V, String> + Send + Sync + 'static,
    {
        let queue = Arc::new(Queue { keys: Mutex::new(Vec::new()), wake: Condvar::new(), closed: AtomicBool::new(false) });
        let (tx, results) = mpsc::channel();
        let job = Arc::new(job);
        for _ in 0..workers {
            let (queue, tx, job, ctx) = (queue.clone(), tx.clone(), job.clone(), ctx.clone());
            std::thread::spawn(move || loop {
                let key = {
                    let mut keys = queue.keys.lock().unwrap();
                    loop {
                        if queue.closed.load(Ordering::Relaxed) {
                            return;
                        }
                        if let Some(k) = keys.pop() {
                            break k;
                        }
                        keys = queue.wake.wait(keys).unwrap();
                    }
                };
                let result = job(&key);
                if tx.send((key, result)).is_err() {
                    return;
                }
                ctx.request_repaint();
            });
        }
        Self { queue, results, slots: HashMap::new(), max_waiting }
    }

    /// The value for `key`, asking for it if it hasn't been yet.
    pub fn request(&mut self, key: &K) -> &Slot<V> {
        if !self.slots.contains_key(key) {
            self.slots.insert(key.clone(), Slot::Pending);
            let mut keys = self.queue.keys.lock().unwrap();
            keys.push(key.clone());
            if keys.len() > self.max_waiting {
                let old = keys.remove(0);
                self.slots.remove(&old);
            }
            self.queue.wake.notify_one();
        }
        &self.slots[key]
    }

    pub fn get(&mut self, key: &K) -> Option<&V> {
        match self.request(key) {
            Slot::Ready(v) => Some(v),
            _ => None,
        }
    }

    /// Takes in finished work; returns the keys that just got ready.
    pub fn poll(&mut self) -> Vec<K> {
        let mut done = Vec::new();
        while let Ok((key, result)) = self.results.try_recv() {
            // Dropped from the queue meanwhile (or forgotten): still keep it.
            let slot = match result {
                Ok(v) => {
                    done.push(key.clone());
                    Slot::Ready(v)
                }
                Err(e) => {
                    eprintln!("load failed: {e}");
                    Slot::Failed
                }
            };
            self.slots.insert(key, slot);
        }
        done
    }

    /// Takes a finished value out (the key then counts as never asked).
    pub fn take(&mut self, key: &K) -> Option<V> {
        match self.slots.remove(key) {
            Some(Slot::Ready(v)) => Some(v),
            Some(other) => {
                self.slots.insert(key.clone(), other);
                None
            }
            None => None,
        }
    }

}

impl<K, V> Drop for Loader<K, V> {
    fn drop(&mut self) {
        self.queue.closed.store(true, Ordering::Relaxed);
        self.queue.wake.notify_all();
    }
}
