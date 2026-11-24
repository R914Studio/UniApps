//! The safe file: one fixed-size file that looks like random bytes.
//!
//! ```text
//! 0      salt (32 bytes), for turning passwords into keys
//! 64     key slot ×3 (1024 bytes each, in a random order): one per password
//! 4096   area of safe 1:  area head (4 KiB, starts with the area salt), blocks…
//!        area of safe 2:  area head, blocks…
//!        (enlargements are appended at the end of the file)
//! ```
//!
//! Everything that isn't encrypted is random, so nothing shows how full a safe
//! is, or that a second safe or a wipe password exists. A password opens the
//! one slot it was sealed with; a slot says which safe it opens (or that it is
//! the wipe password) and holds that safe's master key and where its area is.
//! Blocks are 64 KiB of data, each sealed with a fresh nonce and bound to its
//! place in its safe, so blocks can't be swapped or moved unnoticed.

use crate::crypto::{self, Key, KdfCost, NONCE, TAG};
use rand::RngCore;
use std::fs::{File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::Path;
use std::sync::Arc;

pub const BLOCK: usize = 64 * 1024;
pub const PHYS: u64 = (BLOCK + NONCE + TAG) as u64;
pub const HEADER: u64 = 4096;
pub const AREA_HEAD: u64 = 4096;
const SLOT_LEN: usize = 1024;
const SLOT_PLAIN: usize = SLOT_LEN - NONCE - TAG;
const SLOT_AT: [u64; 3] = [64, 64 + 1024, 64 + 2048];
const MAGIC: &[u8; 8] = b"UNISAFE1";
const SLOT_AAD: &[u8] = b"UniSafe key slot v1";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Safe1,
    Safe2,
    Wipe,
}

/// Where an area starts and how many blocks its first stretch holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AreaRef {
    pub offset: u64,
    pub blocks: u32,
}

/// What a password unlocked.
#[allow(dead_code)] // `role` is checked in tests; the app treats both safes alike
pub enum Unlocked {
    /// Safe 1 or 2: its area and master key.
    Safe { role: Role, area: AreaRef, master: Key },
    /// The wipe password: both areas, and safe 1's key so it can be set up
    /// again, empty, afterwards. (Safe 2's key is never stored here.)
    Wipe { area1: AreaRef, master1: Key, area2: AreaRef },
}

fn slot_plain(role: Role, a: AreaRef, a_key: &Key, b: Option<AreaRef>) -> Vec<u8> {
    let mut p = vec![0u8; SLOT_PLAIN];
    p[..8].copy_from_slice(MAGIC);
    p[8] = match role {
        Role::Safe1 => 1,
        Role::Safe2 => 2,
        Role::Wipe => 3,
    };
    p[16..24].copy_from_slice(&a.offset.to_le_bytes());
    p[24..28].copy_from_slice(&a.blocks.to_le_bytes());
    p[28..60].copy_from_slice(&a_key.0);
    if let Some(b) = b {
        p[60..68].copy_from_slice(&b.offset.to_le_bytes());
        p[68..72].copy_from_slice(&b.blocks.to_le_bytes());
    }
    p
}

fn read_area(p: &[u8], at: usize) -> AreaRef {
    AreaRef {
        offset: u64::from_le_bytes(p[at..at + 8].try_into().unwrap()),
        blocks: u32::from_le_bytes(p[at + 8..at + 12].try_into().unwrap()),
    }
}

/// Fills `len` bytes of `file` from `start` with random data, reporting the
/// fraction done.
pub fn fill_random(file: &mut File, start: u64, len: u64, progress: &mut dyn FnMut(f32)) -> io::Result<()> {
    const CHUNK: usize = 4 << 20;
    let mut rng = crypto::filler();
    let mut buf = vec![0u8; CHUNK];
    file.seek(SeekFrom::Start(start))?;
    let mut done = 0u64;
    while done < len {
        let n = CHUNK.min((len - done) as usize);
        rng.fill_bytes(&mut buf[..n]);
        file.write_all(&buf[..n])?;
        done += n as u64;
        progress(done as f32 / len as f32);
    }
    file.flush()
}

/// Makes a new safe file at `path` holding two safes of `blocks` blocks
/// each, with the three passwords. The whole file is filled with random data
/// first (this is the slow part).
pub fn create(
    path: &Path,
    blocks: [u32; 2],
    passwords: [&str; 3],
    cost: KdfCost,
    progress: &mut dyn FnMut(f32),
) -> io::Result<(Key, Key, AreaRef, AreaRef)> {
    let area1 = AreaRef { offset: HEADER, blocks: blocks[0] };
    let area2 = AreaRef { offset: HEADER + AREA_HEAD + blocks[0] as u64 * PHYS, blocks: blocks[1] };
    let total = area2.offset + AREA_HEAD + blocks[1] as u64 * PHYS;
    let mut file = OpenOptions::new().read(true).write(true).create_new(true).open(path)?;
    file.set_len(total)?;
    fill_random(&mut file, 0, total, progress)?;

    let salt: [u8; 32] = crypto::random_bytes();
    let (m1, m2) = (Key::random(), Key::random());
    // Slot positions in a random order, so a slot's place says nothing.
    let mut order = [0usize, 1, 2];
    let r: [u8; 2] = crypto::random_bytes();
    order.swap(0, r[0] as usize % 3);
    order.swap(1, 1 + r[1] as usize % 2);
    let plains = [
        slot_plain(Role::Safe1, area1, &m1, None),
        slot_plain(Role::Safe2, area2, &m2, None),
        slot_plain(Role::Wipe, area1, &m1, Some(area2)),
    ];
    file.seek(SeekFrom::Start(0))?;
    file.write_all(&salt)?;
    for (i, plain) in plains.iter().enumerate() {
        let key = crypto::password_key(passwords[i], &salt, cost);
        let mut sealed = vec![0u8; SLOT_LEN];
        crypto::seal_into(&key, SLOT_AAD, plain, &mut sealed);
        file.seek(SeekFrom::Start(SLOT_AT[order[i]]))?;
        file.write_all(&sealed)?;
    }
    file.sync_all()?;
    Ok((m1, m2, area1, area2))
}

/// Tries `password` on all three key slots (always all three, so the time
/// taken is the same whichever password it is). `None` = wrong password.
pub fn unlock(path: &Path, password: &str, cost: KdfCost) -> io::Result<Option<Unlocked>> {
    let mut file = File::open(path)?;
    let mut head = vec![0u8; HEADER as usize];
    file.read_exact(&mut head)?;
    let salt: [u8; 32] = head[..32].try_into().unwrap();
    let key = crypto::password_key(password, &salt, cost);
    let mut found = None;
    for at in SLOT_AT {
        let sealed = &head[at as usize..at as usize + SLOT_LEN];
        if let Some(p) = crypto::open(&key, SLOT_AAD, sealed) {
            if &p[..8] == MAGIC && found.is_none() {
                found = Some(p);
            }
        }
    }
    let Some(p) = found else { return Ok(None) };
    let mut master = [0u8; 32];
    master.copy_from_slice(&p[28..60]);
    let master = Key(master);
    Ok(Some(match p[8] {
        1 => Unlocked::Safe { role: Role::Safe1, area: read_area(&p, 16), master },
        2 => Unlocked::Safe { role: Role::Safe2, area: read_area(&p, 16), master },
        _ => Unlocked::Wipe { area1: read_area(&p, 16), master1: master, area2: read_area(&p, 60) },
    }))
}

/// The open safe file, shared by everything that reads and writes it.
#[derive(Clone)]
pub struct Store {
    file: Arc<std::sync::Mutex<File>>,
}

impl Store {
    pub fn open(path: &Path) -> io::Result<Self> {
        let file = OpenOptions::new().read(true).write(true).open(path)?;
        Ok(Store { file: Arc::new(std::sync::Mutex::new(file)) })
    }

    pub fn read_at(&self, offset: u64, buf: &mut [u8]) -> io::Result<()> {
        let mut f = self.file.lock().unwrap();
        f.seek(SeekFrom::Start(offset))?;
        f.read_exact(buf)
    }

    pub fn write_at(&self, offset: u64, buf: &[u8]) -> io::Result<()> {
        let mut f = self.file.lock().unwrap();
        f.seek(SeekFrom::Start(offset))?;
        f.write_all(buf)
    }

    pub fn sync(&self) -> io::Result<()> {
        self.file.lock().unwrap().sync_data()
    }

    pub fn len(&self) -> io::Result<u64> {
        Ok(self.file.lock().unwrap().metadata()?.len())
    }

    /// Adds `bytes` of random data at the end of the file; returns where it starts.
    pub fn append_random(&self, bytes: u64, progress: &mut dyn FnMut(f32)) -> io::Result<u64> {
        let mut f = self.file.lock().unwrap();
        let start = f.metadata()?.len();
        f.set_len(start + bytes)?;
        fill_random(&mut f, start, bytes, progress)?;
        f.sync_all()?;
        Ok(start)
    }

    /// Overwrites `len` bytes from `start` with random data.
    pub fn randomize(&self, start: u64, len: u64, progress: &mut dyn FnMut(f32)) -> io::Result<()> {
        let mut f = self.file.lock().unwrap();
        fill_random(&mut f, start, len, progress)?;
        f.sync_data()
    }
}

/// One stretch of blocks belonging to an area: where its first block is and
/// how many it has.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Extent {
    pub first: u64,
    pub blocks: u32,
}

/// A safe's blocks, addressed 0, 1, 2… across all its extents.
pub struct Area {
    store: Store,
    head: u64,
    extents: Vec<Extent>,
    key: Key,
}

impl Area {
    /// Opens the area whose head is at `area.offset`, with master key `master`.
    pub fn open(store: Store, area: AreaRef, master: &Key) -> io::Result<Self> {
        let mut salt = [0u8; 32];
        store.read_at(area.offset, &mut salt)?;
        Ok(Area {
            store,
            head: area.offset,
            extents: vec![Extent { first: area.offset + AREA_HEAD, blocks: area.blocks }],
            key: crypto::data_key(master, &salt),
        })
    }

    pub fn store(&self) -> &Store {
        &self.store
    }

    pub fn extents(&self) -> &[Extent] {
        &self.extents
    }

    /// Adds the extents after the first (read from the area's superblock).
    pub fn set_extra_extents(&mut self, extra: &[Extent]) {
        self.extents.truncate(1);
        self.extents.extend_from_slice(extra);
    }

    pub fn total_blocks(&self) -> u32 {
        self.extents.iter().map(|e| e.blocks).sum()
    }

    fn place(&self, index: u32) -> io::Result<u64> {
        let mut i = index;
        for e in &self.extents {
            if i < e.blocks {
                return Ok(e.first + i as u64 * PHYS);
            }
            i -= e.blocks;
        }
        Err(io::Error::new(io::ErrorKind::InvalidInput, "block outside the safe"))
    }

    fn aad(&self, index: u32) -> [u8; 12] {
        let mut a = [0u8; 12];
        a[..8].copy_from_slice(&self.head.to_le_bytes());
        a[8..].copy_from_slice(&index.to_le_bytes());
        a
    }

    /// Decrypts block `index`; `None` if it isn't a valid block of this safe.
    pub fn read_block(&self, index: u32) -> io::Result<Option<Vec<u8>>> {
        let mut sealed = vec![0u8; PHYS as usize];
        self.store.read_at(self.place(index)?, &mut sealed)?;
        Ok(crypto::open(&self.key, &self.aad(index), &sealed))
    }

    pub fn write_block(&self, index: u32, plain: &[u8]) -> io::Result<()> {
        assert_eq!(plain.len(), BLOCK);
        let mut sealed = vec![0u8; PHYS as usize];
        crypto::seal_into(&self.key, &self.aad(index), plain, &mut sealed);
        self.store.write_at(self.place(index)?, &sealed)
    }

    /// Overwrites block `index` with random bytes (for freed space).
    pub fn scrub_block(&self, index: u32) -> io::Result<()> {
        let mut junk = vec![0u8; PHYS as usize];
        crypto::filler().fill_bytes(&mut junk);
        self.store.write_at(self.place(index)?, &junk)
    }

    /// Adds `blocks` more blocks at the end of the safe file; returns the new extent.
    pub fn grow(&mut self, blocks: u32, progress: &mut dyn FnMut(f32)) -> io::Result<Extent> {
        let first = self.store.append_random(blocks as u64 * PHYS, progress)?;
        let e = Extent { first, blocks };
        self.extents.push(e);
        Ok(e)
    }
}

/// Destroys an area's salt: from then on nothing in it can be decrypted.
pub fn destroy_area_salt(store: &Store, area: AreaRef) -> io::Result<()> {
    let junk: [u8; 32] = crypto::random_bytes();
    store.write_at(area.offset, &junk)?;
    store.sync()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make(dir: &Path) -> std::path::PathBuf {
        let path = dir.join("safe.bin");
        create(&path, [8, 6], ["one", "two", "wipe"], KdfCost::TEST, &mut |_| {}).unwrap();
        path
    }

    #[test]
    fn each_password_opens_its_own_slot() {
        let dir = tempfile::tempdir().unwrap();
        let path = make(dir.path());
        match unlock(&path, "one", KdfCost::TEST).unwrap() {
            Some(Unlocked::Safe { role: Role::Safe1, area, .. }) => assert_eq!(area, AreaRef { offset: HEADER, blocks: 8 }),
            _ => panic!("password 1 should open safe 1"),
        }
        match unlock(&path, "two", KdfCost::TEST).unwrap() {
            Some(Unlocked::Safe { role: Role::Safe2, area, .. }) => assert_eq!(area.blocks, 6),
            _ => panic!("password 2 should open safe 2"),
        }
        assert!(matches!(unlock(&path, "wipe", KdfCost::TEST).unwrap(), Some(Unlocked::Wipe { .. })));
        assert!(unlock(&path, "wrong", KdfCost::TEST).unwrap().is_none());
        assert!(unlock(&path, "", KdfCost::TEST).unwrap().is_none());
    }

    #[test]
    fn the_file_has_the_promised_size_and_no_readable_text() {
        let dir = tempfile::tempdir().unwrap();
        let path = make(dir.path());
        let bytes = std::fs::read(&path).unwrap();
        assert_eq!(bytes.len() as u64, HEADER + 2 * AREA_HEAD + 14 * PHYS);
        let text = String::from_utf8_lossy(&bytes);
        assert!(!text.contains("UNISAFE"), "the magic must only exist encrypted");
    }

    #[test]
    fn blocks_round_trip_and_are_bound_to_their_place() {
        let dir = tempfile::tempdir().unwrap();
        let path = make(dir.path());
        let Some(Unlocked::Safe { area, master, .. }) = unlock(&path, "one", KdfCost::TEST).unwrap() else { panic!() };
        let a = Area::open(Store::open(&path).unwrap(), area, &master).unwrap();
        let data = vec![7u8; BLOCK];
        a.write_block(3, &data).unwrap();
        assert_eq!(a.read_block(3).unwrap().unwrap(), data);
        // Copy block 3's bytes over block 4: it must not decrypt there.
        let mut raw = vec![0u8; PHYS as usize];
        a.store.read_at(a.place(3).unwrap(), &mut raw).unwrap();
        a.store.write_at(a.place(4).unwrap(), &raw).unwrap();
        assert!(a.read_block(4).unwrap().is_none());
        assert!(a.read_block(8).is_err(), "block 8 is outside an 8-block safe");
    }

    #[test]
    fn destroying_the_salt_makes_blocks_unreadable() {
        let dir = tempfile::tempdir().unwrap();
        let path = make(dir.path());
        let Some(Unlocked::Safe { area, master, .. }) = unlock(&path, "one", KdfCost::TEST).unwrap() else { panic!() };
        let store = Store::open(&path).unwrap();
        Area::open(store.clone(), area, &master).unwrap().write_block(2, &vec![1u8; BLOCK]).unwrap();
        destroy_area_salt(&store, area).unwrap();
        let reopened = Area::open(store, area, &master).unwrap();
        assert!(reopened.read_block(2).unwrap().is_none());
    }
}
