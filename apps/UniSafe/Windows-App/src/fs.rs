//! Files and folders inside one safe.
//!
//! Blocks 0 and 1 of the area hold two copies of the superblock; each change
//! is saved by writing the file list (the index) to fresh blocks and then the
//! superblock with a higher generation into the other copy. If the power
//! fails half-way, the older copy is still whole, so a safe never becomes
//! unreadable. Freed blocks are overwritten with random data.

use crate::container::{Area, Extent, BLOCK};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::io;
use std::time::{SystemTime, UNIX_EPOCH};

pub type Id = u64;
pub const ROOT: Id = 0;
const SB_MAGIC: [u8; 4] = *b"USFS";

#[derive(Debug)]
pub enum FsError {
    NotFound,
    Exists,
    NotEmpty,
    NotADir,
    IsADir,
    Full,
    BadName,
    Io(io::Error),
}

impl std::fmt::Display for FsError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FsError::NotFound => write!(f, "Not found."),
            FsError::Exists => write!(f, "Something with that name is already there."),
            FsError::NotEmpty => write!(f, "The folder isn't empty."),
            FsError::NotADir => write!(f, "Not a folder."),
            FsError::IsADir => write!(f, "That's a folder."),
            FsError::Full => write!(f, "The safe is full. Make it bigger in Settings, or delete some files."),
            FsError::BadName => write!(f, "That name can't be used."),
            FsError::Io(e) => write!(f, "{e}"),
        }
    }
}

impl From<io::Error> for FsError {
    fn from(e: io::Error) -> Self {
        FsError::Io(e)
    }
}

pub type FsResult<T> = Result<T, FsError>;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Node {
    pub parent: Id,
    pub name: String,
    pub dir: bool,
    pub size: u64,
    /// Unix seconds.
    pub created: i64,
    pub modified: i64,
    blocks: Vec<u32>,
}

#[derive(Serialize, Deserialize, Default)]
struct Index {
    next_id: Id,
    nodes: BTreeMap<Id, Node>,
    /// How each folder was last shown (0 = list, 1 = thumbnails). Added
    /// after the first version; older file lists are read with `IndexV1`.
    views: BTreeMap<Id, u8>,
}

/// The file list as the first version wrote it (no folder views).
#[derive(Deserialize)]
struct IndexV1 {
    next_id: Id,
    nodes: BTreeMap<Id, Node>,
}

/// Reads a file list in the current format, or the first version's.
fn decode_index(bytes: &[u8]) -> Option<Index> {
    if let Ok(i) = postcard::from_bytes::<Index>(bytes) {
        return Some(i);
    }
    let v1: IndexV1 = postcard::from_bytes(bytes).ok()?;
    Some(Index { next_id: v1.next_id, nodes: v1.nodes, views: BTreeMap::new() })
}

#[derive(Serialize, Deserialize)]
struct Superblock {
    magic: [u8; 4],
    generation: u64,
    extra_extents: Vec<Extent>,
    index_len: u64,
    index_blocks: Vec<u32>,
}

/// An entry as shown in a folder listing.
#[derive(Clone, Debug)]
#[allow(dead_code)] // `created` is shown later (details view)
pub struct Entry {
    pub id: Id,
    pub name: String,
    pub dir: bool,
    pub size: u64,
    pub created: i64,
    pub modified: i64,
}

pub fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

/// Names Windows accepts for files and folders.
pub fn valid_name(name: &str) -> bool {
    let trimmed = name.trim_end_matches([' ', '.']);
    !trimmed.is_empty()
        && trimmed.len() == name.len()
        && name.chars().count() <= 255
        && !name.chars().any(|c| matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') || (c as u32) < 32)
}

fn key(name: &str) -> String {
    name.to_lowercase()
}

pub struct Fs {
    area: Area,
    generation: u64,
    index: Index,
    index_blocks: Vec<u32>,
    free: BTreeSet<u32>,
    /// (parent, lowercase name) → id, for fast lookups.
    names: HashMap<(Id, String), Id>,
    dirty: bool,
    /// Freed blocks still to be overwritten with random data.
    scrub: Vec<u32>,
    /// The last few decrypted blocks, for small reads and writes.
    cache: Vec<(u32, Vec<u8>)>,
}

impl Fs {
    /// Opens a safe's files. A safe without a valid superblock (new, or after
    /// a wipe) opens empty.
    pub fn open(area: Area) -> io::Result<Fs> {
        let mut best: Option<Superblock> = None;
        for i in 0..2 {
            if let Some(plain) = area.read_block(i)? {
                if let Some(sb) = decode_superblock(&plain) {
                    if best.as_ref().is_none_or(|b| sb.generation > b.generation) {
                        best = Some(sb);
                    }
                }
            }
        }
        let mut fs = Fs {
            area,
            generation: 0,
            index: Index::default(),
            index_blocks: Vec::new(),
            free: BTreeSet::new(),
            names: HashMap::new(),
            dirty: false,
            scrub: Vec::new(),
            cache: Vec::new(),
        };
        match best {
            Some(sb) => {
                fs.area.set_extra_extents(&sb.extra_extents);
                let mut bytes = Vec::with_capacity(sb.index_len as usize);
                for &b in &sb.index_blocks {
                    let plain = fs
                        .area
                        .read_block(b)?
                        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "The safe's file list is damaged."))?;
                    bytes.extend_from_slice(&plain);
                }
                bytes.truncate(sb.index_len as usize);
                fs.index = decode_index(&bytes)
                    .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "The safe's file list is damaged."))?;
                fs.generation = sb.generation;
                fs.index_blocks = sb.index_blocks;
            }
            None => {
                fs.index.next_id = 1;
                fs.index.nodes.insert(ROOT, Node { parent: ROOT, name: String::new(), dir: true, size: 0, created: now(), modified: now(), blocks: vec![] });
                fs.dirty = true;
            }
        }
        fs.rebuild();
        Ok(fs)
    }

    fn rebuild(&mut self) {
        let mut used: BTreeSet<u32> = self.index_blocks.iter().copied().collect();
        self.names.clear();
        for (&id, n) in &self.index.nodes {
            used.extend(n.blocks.iter().copied());
            if id != ROOT {
                self.names.insert((n.parent, key(&n.name)), id);
            }
        }
        self.free = (2..self.area.total_blocks()).filter(|b| !used.contains(b)).collect();
    }

    /// Saves the file list (only if something changed).
    pub fn commit(&mut self) -> FsResult<()> {
        if !self.dirty {
            return Ok(());
        }
        let bytes = postcard::to_allocvec(&self.index).map_err(|e| io::Error::other(e.to_string()))?;
        let count = bytes.len().div_ceil(BLOCK).max(1);
        if self.free.len() < count {
            return Err(FsError::Full);
        }
        let new_blocks: Vec<u32> = (0..count).map(|_| self.free.pop_first().unwrap()).collect();
        for (i, &b) in new_blocks.iter().enumerate() {
            let mut chunk = vec![0u8; BLOCK];
            let part = &bytes[(i * BLOCK).min(bytes.len())..((i + 1) * BLOCK).min(bytes.len())];
            chunk[..part.len()].copy_from_slice(part);
            self.area.write_block(b, &chunk)?;
        }
        let sb = Superblock {
            magic: SB_MAGIC,
            generation: self.generation + 1,
            extra_extents: self.area.extents()[1..].to_vec(),
            index_len: bytes.len() as u64,
            index_blocks: new_blocks.clone(),
        };
        let sb_bytes = postcard::to_allocvec(&sb).map_err(|e| io::Error::other(e.to_string()))?;
        if sb_bytes.len() + 4 > BLOCK {
            return Err(FsError::Full);
        }
        let mut block = vec![0u8; BLOCK];
        block[..4].copy_from_slice(&(sb_bytes.len() as u32).to_le_bytes());
        block[4..4 + sb_bytes.len()].copy_from_slice(&sb_bytes);
        self.area.store().sync()?;
        self.area.write_block(((self.generation + 1) % 2) as u32, &block)?;
        self.area.store().sync()?;
        self.generation += 1;
        let old = std::mem::replace(&mut self.index_blocks, new_blocks);
        self.scrub.extend(old.iter().copied());
        self.free.extend(old);
        self.dirty = false;
        Ok(())
    }

    /// Overwrites up to `max` freed blocks with random data; returns how many
    /// are still waiting.
    pub fn scrub_some(&mut self, max: usize) -> io::Result<usize> {
        for _ in 0..max {
            let Some(b) = self.scrub.pop() else { break };
            if self.free.contains(&b) {
                self.area.scrub_block(b)?;
            }
        }
        Ok(self.scrub.len())
    }

    pub fn scrub_all(&mut self) -> io::Result<()> {
        while self.scrub_some(64)? > 0 {}
        Ok(())
    }

    pub fn free_bytes(&self) -> u64 {
        self.free.len() as u64 * BLOCK as u64
    }

    /// The usable size (without the superblocks and the block kept free for
    /// saving the file list).
    pub fn capacity_bytes(&self) -> u64 {
        (self.area.total_blocks().saturating_sub(3)) as u64 * BLOCK as u64
    }

    /// Makes the safe bigger by `bytes` (rounded up to whole blocks).
    pub fn grow(&mut self, bytes: u64, progress: &mut dyn FnMut(f32)) -> FsResult<()> {
        let blocks = bytes.div_ceil(BLOCK as u64).min(u32::MAX as u64 / 2) as u32;
        let before = self.area.total_blocks();
        self.area.grow(blocks, progress)?;
        self.free.extend(before..before + blocks);
        self.dirty = true;
        self.commit()
    }

    /// How folder `dir` was last shown: `Some(true)` = thumbnails.
    pub fn view(&self, dir: Id) -> Option<bool> {
        self.index.views.get(&dir).map(|&v| v == 1)
    }

    /// Remembers how folder `dir` is shown (saved with the next commit).
    pub fn set_view(&mut self, dir: Id, thumbnails: bool) {
        let v = u8::from(thumbnails);
        if self.index.views.get(&dir) != Some(&v) {
            self.index.views.insert(dir, v);
            self.dirty = true;
        }
    }

    // ---------- Looking things up ----------

    pub fn node(&self, id: Id) -> FsResult<&Node> {
        self.index.nodes.get(&id).ok_or(FsError::NotFound)
    }

    pub fn entry(&self, id: Id) -> FsResult<Entry> {
        let n = self.node(id)?;
        Ok(Entry { id, name: n.name.clone(), dir: n.dir, size: n.size, created: n.created, modified: n.modified })
    }

    pub fn child(&self, parent: Id, name: &str) -> Option<Id> {
        self.names.get(&(parent, key(name))).copied()
    }

    pub fn list(&self, dir: Id) -> FsResult<Vec<Entry>> {
        if !self.node(dir)?.dir {
            return Err(FsError::NotADir);
        }
        let mut out: Vec<Entry> = self
            .index
            .nodes
            .iter()
            .filter(|(&id, n)| id != ROOT && n.parent == dir)
            .map(|(&id, n)| Entry { id, name: n.name.clone(), dir: n.dir, size: n.size, created: n.created, modified: n.modified })
            .collect();
        out.sort_by(|a, b| b.dir.cmp(&a.dir).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
        Ok(out)
    }

    /// Finds `\a\b\c` (or `a/b/c`) from the root.
    pub fn resolve(&self, path: &str) -> Option<Id> {
        let mut id = ROOT;
        for part in path.split(['\\', '/']).filter(|p| !p.is_empty()) {
            id = self.child(id, part)?;
        }
        Some(id)
    }

    /// The path of `id`, like `\Photos\2024\a.jpg`.
    pub fn path_of(&self, id: Id) -> String {
        let mut parts = Vec::new();
        let mut cur = id;
        while cur != ROOT {
            let Some(n) = self.index.nodes.get(&cur) else { break };
            parts.push(n.name.clone());
            cur = n.parent;
        }
        parts.reverse();
        format!("\\{}", parts.join("\\"))
    }

    fn is_inside(&self, id: Id, ancestor: Id) -> bool {
        let mut cur = id;
        loop {
            if cur == ancestor {
                return true;
            }
            if cur == ROOT {
                return false;
            }
            cur = match self.index.nodes.get(&cur) {
                Some(n) => n.parent,
                None => return false,
            };
        }
    }

    // ---------- Changing things ----------

    fn add(&mut self, parent: Id, name: &str, dir: bool) -> FsResult<Id> {
        if !valid_name(name) {
            return Err(FsError::BadName);
        }
        if !self.node(parent)?.dir {
            return Err(FsError::NotADir);
        }
        if self.child(parent, name).is_some() {
            return Err(FsError::Exists);
        }
        let id = self.index.next_id;
        self.index.next_id += 1;
        let t = now();
        self.index.nodes.insert(id, Node { parent, name: name.to_string(), dir, size: 0, created: t, modified: t, blocks: vec![] });
        self.names.insert((parent, key(name)), id);
        self.touch(parent);
        self.dirty = true;
        Ok(id)
    }

    pub fn mkdir(&mut self, parent: Id, name: &str) -> FsResult<Id> {
        self.add(parent, name, true)
    }

    pub fn create_file(&mut self, parent: Id, name: &str) -> FsResult<Id> {
        self.add(parent, name, false)
    }

    fn touch(&mut self, id: Id) {
        if let Some(n) = self.index.nodes.get_mut(&id) {
            n.modified = now();
        }
    }

    pub fn set_times(&mut self, id: Id, created: Option<i64>, modified: Option<i64>) -> FsResult<()> {
        let n = self.index.nodes.get_mut(&id).ok_or(FsError::NotFound)?;
        if let Some(c) = created {
            n.created = c;
        }
        if let Some(m) = modified {
            n.modified = m;
        }
        self.dirty = true;
        Ok(())
    }

    /// Moves and/or renames `id` into `new_parent` as `new_name`. With
    /// `replace`, an existing file of that name is deleted first.
    pub fn rename(&mut self, id: Id, new_parent: Id, new_name: &str, replace: bool) -> FsResult<()> {
        if id == ROOT {
            return Err(FsError::BadName);
        }
        if !valid_name(new_name) {
            return Err(FsError::BadName);
        }
        if !self.node(new_parent)?.dir {
            return Err(FsError::NotADir);
        }
        if self.node(id)?.dir && self.is_inside(new_parent, id) {
            return Err(FsError::BadName); // a folder can't go inside itself
        }
        if let Some(existing) = self.child(new_parent, new_name).filter(|&e| e != id) {
            if !replace || self.node(existing)?.dir {
                return Err(FsError::Exists);
            }
            self.remove(existing)?;
        }
        let n = self.index.nodes.get(&id).unwrap().clone();
        self.names.remove(&(n.parent, key(&n.name)));
        let node = self.index.nodes.get_mut(&id).unwrap();
        node.parent = new_parent;
        node.name = new_name.to_string();
        self.names.insert((new_parent, key(new_name)), id);
        self.touch(n.parent);
        self.touch(new_parent);
        self.dirty = true;
        Ok(())
    }

    /// Deletes a file or an empty folder; its space is scrubbed.
    pub fn remove(&mut self, id: Id) -> FsResult<()> {
        if id == ROOT {
            return Err(FsError::BadName);
        }
        let n = self.node(id)?.clone();
        if n.dir && self.index.nodes.values().any(|c| c.parent == id) {
            return Err(FsError::NotEmpty);
        }
        self.release(&n.blocks);
        self.index.nodes.remove(&id);
        self.index.views.remove(&id);
        self.names.remove(&(n.parent, key(&n.name)));
        self.touch(n.parent);
        self.dirty = true;
        Ok(())
    }

    /// Deletes a file, or a folder with everything in it.
    pub fn remove_all(&mut self, id: Id) -> FsResult<()> {
        let children: Vec<Id> = self.index.nodes.iter().filter(|(&c, n)| c != ROOT && n.parent == id).map(|(&c, _)| c).collect();
        for c in children {
            self.remove_all(c)?;
        }
        self.remove(id)
    }

    fn release(&mut self, blocks: &[u32]) {
        for &b in blocks {
            self.cache.retain(|(c, _)| *c != b);
            self.free.insert(b);
            self.scrub.push(b);
        }
    }

    // ---------- File contents ----------

    fn load(&mut self, block: u32) -> FsResult<Vec<u8>> {
        if let Some((_, data)) = self.cache.iter().find(|(b, _)| *b == block) {
            return Ok(data.clone());
        }
        let data = self
            .area
            .read_block(block)?
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "A block of this file is damaged."))?;
        self.remember(block, data.clone());
        Ok(data)
    }

    fn remember(&mut self, block: u32, data: Vec<u8>) {
        self.cache.retain(|(b, _)| *b != block);
        self.cache.push((block, data));
        if self.cache.len() > 16 {
            self.cache.remove(0);
        }
    }

    fn store(&mut self, block: u32, data: Vec<u8>) -> FsResult<()> {
        self.area.write_block(block, &data)?;
        self.remember(block, data);
        Ok(())
    }

    /// Reads up to `buf.len()` bytes at `offset`; returns how many were read.
    pub fn read(&mut self, id: Id, offset: u64, buf: &mut [u8]) -> FsResult<usize> {
        let n = self.node(id)?;
        if n.dir {
            return Err(FsError::IsADir);
        }
        if offset >= n.size {
            return Ok(0);
        }
        let len = (buf.len() as u64).min(n.size - offset) as usize;
        let blocks = n.blocks.clone();
        let mut done = 0;
        while done < len {
            let pos = offset + done as u64;
            let bi = (pos / BLOCK as u64) as usize;
            let within = (pos % BLOCK as u64) as usize;
            let take = (BLOCK - within).min(len - done);
            let data = self.load(blocks[bi])?;
            buf[done..done + take].copy_from_slice(&data[within..within + take]);
            done += take;
        }
        Ok(len)
    }

    /// Writes `data` at `offset`, growing the file as needed.
    pub fn write(&mut self, id: Id, offset: u64, data: &[u8]) -> FsResult<()> {
        if self.node(id)?.dir {
            return Err(FsError::IsADir);
        }
        let end = offset + data.len() as u64;
        if end > self.node(id)?.size {
            self.set_size(id, end)?;
        }
        let blocks = self.node(id)?.blocks.clone();
        let mut done = 0;
        while done < data.len() {
            let pos = offset + done as u64;
            let bi = (pos / BLOCK as u64) as usize;
            let within = (pos % BLOCK as u64) as usize;
            let take = (BLOCK - within).min(data.len() - done);
            let mut block = if take == BLOCK { vec![0u8; BLOCK] } else { self.load(blocks[bi])? };
            block[within..within + take].copy_from_slice(&data[done..done + take]);
            self.store(blocks[bi], block)?;
            done += take;
        }
        self.touch(id);
        self.dirty = true;
        Ok(())
    }

    /// Changes a file's length: new space reads as zeros, cut-off space is freed.
    pub fn set_size(&mut self, id: Id, size: u64) -> FsResult<()> {
        let n = self.node(id)?.clone();
        if n.dir {
            return Err(FsError::IsADir);
        }
        let need = size.div_ceil(BLOCK as u64) as usize;
        let mut blocks = n.blocks.clone();
        if need > blocks.len() {
            let more = need - blocks.len();
            if self.free.len() < more + 1 {
                return Err(FsError::Full);
            }
            // The old last block may hold old bytes past the old end: zero them.
            if n.size % BLOCK as u64 != 0 {
                if let Some(&last) = blocks.last() {
                    let mut b = self.load(last)?;
                    b[(n.size % BLOCK as u64) as usize..].fill(0);
                    self.store(last, b)?;
                }
            }
            for _ in 0..more {
                let b = self.free.pop_first().unwrap();
                self.store(b, vec![0u8; BLOCK])?;
                blocks.push(b);
            }
        } else if need < blocks.len() {
            let cut: Vec<u32> = blocks.split_off(need);
            self.release(&cut);
        }
        // Zero what lies past the new end inside the last block.
        if size < n.size && size % BLOCK as u64 != 0 {
            if let Some(&last) = blocks.last() {
                let mut b = self.load(last)?;
                b[(size % BLOCK as u64) as usize..].fill(0);
                self.store(last, b)?;
            }
        }
        let node = self.index.nodes.get_mut(&id).unwrap();
        node.blocks = blocks;
        node.size = size;
        node.modified = now();
        self.dirty = true;
        Ok(())
    }
}

fn decode_superblock(block: &[u8]) -> Option<Superblock> {
    let len = u32::from_le_bytes(block[..4].try_into().ok()?) as usize;
    if len == 0 || len + 4 > block.len() {
        return None;
    }
    let sb: Superblock = postcard::from_bytes(&block[4..4 + len]).ok()?;
    (sb.magic == SB_MAGIC).then_some(sb)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::container::{self, Store, Unlocked};
    use crate::crypto::KdfCost;

    fn open_safe(path: &std::path::Path, password: &str) -> Fs {
        let Some(Unlocked::Safe { area, master, .. }) = container::unlock(path, password, KdfCost::TEST).unwrap() else { panic!("unlock") };
        Fs::open(Area::open(Store::open(path).unwrap(), area, &master).unwrap()).unwrap()
    }

    fn new_safe(dir: &std::path::Path) -> std::path::PathBuf {
        let path = dir.join("safe.bin");
        container::create(&path, [64, 32], ["one", "two", "wipe"], KdfCost::TEST, &mut |_| {}).unwrap();
        path
    }

    #[test]
    fn files_and_folders_survive_reopening() {
        let dir = tempfile::tempdir().unwrap();
        let path = new_safe(dir.path());
        let content: Vec<u8> = (0..200_000u32).map(|i| (i * 7) as u8).collect();
        {
            let mut fs = open_safe(&path, "one");
            let photos = fs.mkdir(ROOT, "Photos").unwrap();
            let f = fs.create_file(photos, "a.bin").unwrap();
            fs.write(f, 0, &content).unwrap();
            fs.commit().unwrap();
        }
        let mut fs = open_safe(&path, "one");
        let f = fs.resolve("\\photos\\A.BIN").expect("case-insensitive lookup");
        assert_eq!(fs.node(f).unwrap().size, content.len() as u64);
        let mut back = vec![0u8; content.len()];
        assert_eq!(fs.read(f, 0, &mut back).unwrap(), content.len());
        assert_eq!(back, content);
        assert_eq!(fs.path_of(f), "\\Photos\\a.bin");
    }

    #[test]
    fn the_two_safes_are_separate() {
        let dir = tempfile::tempdir().unwrap();
        let path = new_safe(dir.path());
        {
            let mut one = open_safe(&path, "one");
            one.create_file(ROOT, "secret one.txt").unwrap();
            one.commit().unwrap();
            let mut two = open_safe(&path, "two");
            two.create_file(ROOT, "secret two.txt").unwrap();
            two.commit().unwrap();
        }
        let names = |pw| open_safe(&path, pw).list(ROOT).unwrap().into_iter().map(|e| e.name).collect::<Vec<_>>();
        assert_eq!(names("one"), ["secret one.txt"]);
        assert_eq!(names("two"), ["secret two.txt"]);
    }

    #[test]
    fn writes_in_the_middle_and_resizing_work() {
        let dir = tempfile::tempdir().unwrap();
        let mut fs = open_safe(&new_safe(dir.path()), "one");
        let f = fs.create_file(ROOT, "x").unwrap();
        fs.write(f, 0, &vec![1u8; 100_000]).unwrap();
        fs.write(f, 70_000, b"HELLO").unwrap();
        let mut b = [0u8; 5];
        fs.read(f, 70_000, &mut b).unwrap();
        assert_eq!(&b, b"HELLO");
        fs.set_size(f, 10).unwrap();
        fs.set_size(f, 200_000).unwrap();
        let mut tail = vec![9u8; 50];
        fs.read(f, 10, &mut tail).unwrap();
        assert!(tail.iter().all(|&x| x == 0), "growing again must read zeros, not old bytes");
        fs.write(f, 150_000, b"end").unwrap();
        assert_eq!(fs.node(f).unwrap().size, 200_000);
    }

    #[test]
    fn rename_move_and_delete() {
        let dir = tempfile::tempdir().unwrap();
        let mut fs = open_safe(&new_safe(dir.path()), "one");
        let a = fs.mkdir(ROOT, "A").unwrap();
        let b = fs.mkdir(ROOT, "B").unwrap();
        let f = fs.create_file(a, "f.txt").unwrap();
        assert!(matches!(fs.create_file(a, "F.TXT"), Err(FsError::Exists)));
        fs.rename(f, b, "g.txt", false).unwrap();
        assert!(fs.resolve("A\\f.txt").is_none());
        assert_eq!(fs.resolve("B\\g.txt"), Some(f));
        assert!(matches!(fs.rename(a, a, "inside", false), Err(FsError::BadName)));
        assert!(matches!(fs.remove(b), Err(FsError::NotEmpty)));
        fs.remove_all(b).unwrap();
        assert!(fs.resolve("B").is_none());
        assert!(matches!(fs.create_file(ROOT, "bad:name"), Err(FsError::BadName)));
    }

    #[test]
    fn a_full_safe_says_so_and_freed_space_is_reused() {
        let dir = tempfile::tempdir().unwrap();
        let mut fs = open_safe(&new_safe(dir.path()), "two"); // 32 blocks
        let f = fs.create_file(ROOT, "big").unwrap();
        assert!(matches!(fs.write(f, 0, &vec![0u8; 40 * BLOCK]), Err(FsError::Full)));
        fs.write(f, 0, &vec![0u8; 20 * BLOCK]).unwrap();
        fs.commit().unwrap();
        fs.remove(f).unwrap();
        fs.commit().unwrap();
        fs.scrub_all().unwrap();
        let g = fs.create_file(ROOT, "again").unwrap();
        fs.write(g, 0, &vec![1u8; 20 * BLOCK]).unwrap();
        fs.commit().unwrap();
    }

    #[test]
    fn growing_keeps_files_and_adds_space() {
        let dir = tempfile::tempdir().unwrap();
        let path = new_safe(dir.path());
        {
            let mut fs = open_safe(&path, "two");
            let f = fs.create_file(ROOT, "keep").unwrap();
            fs.write(f, 0, b"kept").unwrap();
            let before = fs.capacity_bytes();
            fs.grow(10 * BLOCK as u64, &mut |_| {}).unwrap();
            assert_eq!(fs.capacity_bytes(), before + 10 * BLOCK as u64);
            let big = fs.create_file(ROOT, "big").unwrap();
            fs.write(big, 0, &vec![3u8; 35 * BLOCK]).unwrap();
            fs.commit().unwrap();
        }
        let mut fs = open_safe(&path, "two");
        let mut b = [0u8; 4];
        fs.read(fs.resolve("keep").unwrap(), 0, &mut b).unwrap();
        assert_eq!(&b, b"kept");
        assert_eq!(fs.node(fs.resolve("big").unwrap()).unwrap().size, 35 * BLOCK as u64);
        // Safe 1 is untouched by safe 2 growing.
        assert!(open_safe(&path, "one").list(ROOT).unwrap().is_empty());
    }

    #[test]
    fn folder_views_are_remembered_and_old_file_lists_still_open() {
        let dir = tempfile::tempdir().unwrap();
        let path = new_safe(dir.path());
        {
            let mut fs = open_safe(&path, "one");
            let photos = fs.mkdir(ROOT, "Photos").unwrap();
            fs.set_view(photos, true);
            fs.commit().unwrap();
        }
        let fs = open_safe(&path, "one");
        let photos = fs.resolve("Photos").unwrap();
        assert_eq!(fs.view(photos), Some(true));
        assert_eq!(fs.view(ROOT), None);

        // A file list written by the first version (without views).
        #[derive(Serialize)]
        struct OldIndex<'a> {
            next_id: Id,
            nodes: &'a BTreeMap<Id, Node>,
        }
        let old = postcard::to_allocvec(&OldIndex { next_id: fs.index.next_id, nodes: &fs.index.nodes }).unwrap();
        let read = decode_index(&old).expect("old format still reads");
        assert_eq!(read.nodes.len(), fs.index.nodes.len());
        assert!(read.views.is_empty());
    }

    #[test]
    fn an_unfinished_save_leaves_the_last_good_state() {
        let dir = tempfile::tempdir().unwrap();
        let path = new_safe(dir.path());
        {
            let mut fs = open_safe(&path, "one");
            fs.create_file(ROOT, "saved").unwrap();
            fs.commit().unwrap();
            fs.create_file(ROOT, "not saved").unwrap();
            // dropped without commit, like a crash
        }
        let names: Vec<String> = open_safe(&path, "one").list(ROOT).unwrap().into_iter().map(|e| e.name).collect();
        assert_eq!(names, ["saved"]);
    }
}
