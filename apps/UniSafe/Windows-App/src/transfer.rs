//! Copying files into and out of the safe, in the background with progress.

use crate::fs::{Fs, Id};
use eframe::egui;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

const CHUNK: usize = 1 << 20;

#[derive(Default)]
pub struct JobState {
    pub title: String,
    pub done: u64,
    pub total: u64,
    pub current: String,
    pub finished: bool,
    pub error: Option<String>,
    /// Imports: the originals that went into the safe completely.
    pub imported: Vec<PathBuf>,
}

pub type Job = Arc<Mutex<JobState>>;

fn job(title: &str) -> Job {
    Arc::new(Mutex::new(JobState { title: title.into(), ..Default::default() }))
}

fn size_of(path: &Path) -> u64 {
    match fs::symlink_metadata(path) {
        Ok(m) if m.is_dir() => fs::read_dir(path).map_or(0, |rd| rd.flatten().map(|e| size_of(&e.path())).sum()),
        Ok(m) => m.len(),
        Err(_) => 0,
    }
}

/// "name.ext", "name (2).ext", … whichever is free in `taken`.
pub fn free_name(name: &str, taken: impl Fn(&str) -> bool) -> String {
    if !taken(name) {
        return name.to_string();
    }
    let (stem, ext) = match name.rfind('.') {
        Some(i) if i > 0 => (&name[..i], &name[i..]),
        _ => (name, ""),
    };
    (2..).map(|n| format!("{stem} ({n}){ext}")).find(|c| !taken(c)).unwrap()
}

fn unix(t: std::io::Result<std::time::SystemTime>) -> Option<i64> {
    t.ok()?.duration_since(std::time::UNIX_EPOCH).ok().map(|d| d.as_secs() as i64)
}

/// Copies `sources` (files and folders) into folder `target` of the safe.
pub fn import(fs: Arc<Mutex<Fs>>, sources: Vec<PathBuf>, target: Id, ctx: egui::Context) -> Job {
    let state = job("Adding to the safe");
    let st = state.clone();
    std::thread::spawn(move || {
        st.lock().unwrap().total = sources.iter().map(|p| size_of(p)).sum();
        let mut result = Ok(());
        for src in &sources {
            result = import_one(&fs, src, target, &st, &ctx);
            if result.is_err() {
                break;
            }
            st.lock().unwrap().imported.push(src.clone());
        }
        let commit = fs.lock().unwrap().commit();
        let mut s = st.lock().unwrap();
        if let Err(e) = result.and(commit.map_err(|e| e.to_string())) {
            s.error = Some(e);
        }
        s.finished = true;
        ctx.request_repaint();
    });
    state
}

fn import_one(fs: &Arc<Mutex<Fs>>, src: &Path, parent: Id, st: &Job, ctx: &egui::Context) -> Result<(), String> {
    let meta = fs::metadata(src).map_err(|e| format!("{}: {e}", src.display()))?;
    let name = src.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "Untitled".into());
    let unique = {
        let f = fs.lock().unwrap();
        free_name(&name, |n| f.child(parent, n).is_some())
    };
    if meta.is_dir() {
        let id = fs.lock().unwrap().mkdir(parent, &unique).map_err(|e| e.to_string())?;
        let mut entries: Vec<PathBuf> = fs::read_dir(src).map_err(|e| e.to_string())?.flatten().map(|e| e.path()).collect();
        entries.sort();
        for e in entries {
            import_one(fs, &e, id, st, ctx)?;
        }
        return Ok(());
    }
    st.lock().unwrap().current = name.clone();
    let id = fs.lock().unwrap().create_file(parent, &unique).map_err(|e| e.to_string())?;
    let copied = (|| -> Result<(), String> {
        let mut file = File::open(src).map_err(|e| format!("{}: {e}", src.display()))?;
        let mut buf = vec![0u8; CHUNK];
        let mut offset = 0u64;
        loop {
            let n = file.read(&mut buf).map_err(|e| e.to_string())?;
            if n == 0 {
                break;
            }
            fs.lock().unwrap().write(id, offset, &buf[..n]).map_err(|e| e.to_string())?;
            offset += n as u64;
            st.lock().unwrap().done += n as u64;
            ctx.request_repaint();
        }
        Ok(())
    })();
    let mut f = fs.lock().unwrap();
    if let Err(e) = copied {
        let _ = f.remove(id); // no half-copied files in the safe
        return Err(e);
    }
    let _ = f.set_times(id, unix(meta.created()), unix(meta.modified()));
    Ok(())
}

/// Copies `ids` (files and folders) from the safe into the folder `dest`.
pub fn export(fs: Arc<Mutex<Fs>>, ids: Vec<Id>, dest: PathBuf, ctx: egui::Context) -> Job {
    let state = job("Exporting");
    let st = state.clone();
    std::thread::spawn(move || {
        {
            let f = fs.lock().unwrap();
            st.lock().unwrap().total = ids.iter().map(|&id| tree_size(&f, id)).sum();
        }
        let mut result = Ok(());
        for &id in &ids {
            result = export_one(&fs, id, &dest, &st, &ctx);
            if result.is_err() {
                break;
            }
        }
        let mut s = st.lock().unwrap();
        if let Err(e) = result {
            s.error = Some(e);
        }
        s.finished = true;
        ctx.request_repaint();
    });
    state
}

fn tree_size(f: &Fs, id: Id) -> u64 {
    match f.node(id) {
        Ok(n) if n.dir => f.list(id).map_or(0, |l| l.iter().map(|e| tree_size(f, e.id)).sum()),
        Ok(n) => n.size,
        Err(_) => 0,
    }
}

fn export_one(fs: &Arc<Mutex<Fs>>, id: Id, dest: &Path, st: &Job, ctx: &egui::Context) -> Result<(), String> {
    let entry = fs.lock().unwrap().entry(id).map_err(|e| e.to_string())?;
    let name = free_name(&entry.name, |n| dest.join(n).exists());
    let target = dest.join(&name);
    if entry.dir {
        fs::create_dir_all(&target).map_err(|e| format!("{}: {e}", target.display()))?;
        let children = fs.lock().unwrap().list(id).map_err(|e| e.to_string())?;
        for c in children {
            export_one(fs, c.id, &target, st, ctx)?;
        }
        return Ok(());
    }
    st.lock().unwrap().current = entry.name.clone();
    let mut out = File::create(&target).map_err(|e| format!("{}: {e}", target.display()))?;
    let mut buf = vec![0u8; CHUNK];
    let mut offset = 0u64;
    loop {
        let n = fs.lock().unwrap().read(id, offset, &mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        out.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        offset += n as u64;
        st.lock().unwrap().done += n as u64;
        ctx.request_repaint();
    }
    Ok(())
}

/// Securely deletes the originals of an import.
pub fn shred(paths: Vec<PathBuf>, ctx: egui::Context) -> Job {
    let state = job("Securely deleting the originals");
    let st = state.clone();
    std::thread::spawn(move || {
        st.lock().unwrap().total = paths.iter().map(|p| size_of(p)).sum();
        for p in &paths {
            st.lock().unwrap().current = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let size = size_of(p);
            if let Err(e) = crate::shred::delete_path(p) {
                st.lock().unwrap().error = Some(format!("{}: {e}", p.display()));
                break;
            }
            st.lock().unwrap().done += size;
            ctx.request_repaint();
        }
        st.lock().unwrap().finished = true;
        ctx.request_repaint();
    });
    state
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn free_names_count_up() {
        let taken = ["a.txt", "a (2).txt", "b"];
        assert_eq!(free_name("c.txt", |n| taken.contains(&n)), "c.txt");
        assert_eq!(free_name("a.txt", |n| taken.contains(&n)), "a (3).txt");
        assert_eq!(free_name("b", |n| taken.contains(&n)), "b (2)");
        assert_eq!(free_name(".hidden", |n| n == ".hidden"), ".hidden (2)");
    }
}
