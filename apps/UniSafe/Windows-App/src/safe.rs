//! Opening a safe with a password, and the wipe.

use crate::container::{self, Area, AreaRef, Store, Unlocked, AREA_HEAD, BLOCK, HEADER, PHYS};
use crate::crypto::KdfCost;
use crate::fs::{Fs, FsError};
use std::io;
use std::path::Path;

/// What a password did.
pub enum Opened {
    /// A safe is open (safe 1, safe 2, or, after a wipe, the empty safe).
    Safe(Fs),
    Wrong,
}

/// Bytes a safe of `bytes` needs in the safe file.
pub fn blocks_for(bytes: u64) -> u32 {
    // +2 for the superblocks and +1 kept free for saving the file list, so
    // the whole size asked for is usable.
    (bytes.div_ceil(BLOCK as u64) + 3).min(u32::MAX as u64 / 2) as u32
}

/// Size of a safe file holding two safes of these sizes.
pub fn file_size(bytes: [u64; 2]) -> u64 {
    HEADER + 2 * AREA_HEAD + (blocks_for(bytes[0]) as u64 + blocks_for(bytes[1]) as u64) * PHYS
}

/// Creates a new safe file with two empty safes and the three passwords.
pub fn create(path: &Path, bytes: [u64; 2], passwords: [&str; 3], cost: KdfCost, progress: &mut dyn FnMut(f32)) -> Result<(), FsError> {
    let blocks = [blocks_for(bytes[0]), blocks_for(bytes[1])];
    let (m1, m2, a1, a2) = container::create(path, blocks, passwords, cost, progress)?;
    let store = Store::open(path)?;
    for (area, master) in [(a1, m1), (a2, m2)] {
        let mut fs = Fs::open(Area::open(store.clone(), area, &master)?)?;
        fs.commit()?;
    }
    Ok(())
}

/// Opens the safe that `password` belongs to. The wipe password first wipes
/// both safes (calling `wiping` with the progress) and then opens the empty
/// safe 1, so it looks like any other safe.
pub fn open(path: &Path, password: &str, cost: KdfCost, wiping: &mut dyn FnMut(f32)) -> Result<Opened, FsError> {
    match container::unlock(path, password, cost)? {
        None => Ok(Opened::Wrong),
        Some(Unlocked::Safe { area, master, .. }) => {
            let store = Store::open(path)?;
            Ok(Opened::Safe(Fs::open(Area::open(store, area, &master)?)?))
        }
        Some(Unlocked::Wipe { area1, master1, area2 }) => {
            wipe(path, area1, area2, wiping)?;
            let store = Store::open(path)?;
            let mut fs = Fs::open(Area::open(store, area1, &master1)?)?;
            fs.commit()?;
            Ok(Opened::Safe(fs))
        }
    }
}

/// Destroys both safes: first their salts (instantly nothing can be
/// decrypted any more), then every byte after the key slots is overwritten
/// with random data. The key slots stay, so all passwords keep working.
fn wipe(path: &Path, area1: AreaRef, area2: AreaRef, progress: &mut dyn FnMut(f32)) -> io::Result<()> {
    let store = Store::open(path)?;
    container::destroy_area_salt(&store, area1)?;
    container::destroy_area_salt(&store, area2)?;
    let len = store.len()?;
    store.randomize(HEADER, len - HEADER, progress)
}

/// Destroys a whole safe file for good: overwritten with random data, then
/// deleted (uninstall's "delete the safe permanently").
pub fn destroy_file(path: &Path, progress: &mut dyn FnMut(f32)) -> io::Result<()> {
    let store = Store::open(path)?;
    let len = store.len()?;
    store.randomize(0, len, progress)?;
    drop(store);
    crate::shred::delete_file(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fs::ROOT;

    /// Makes a real-strength safe for trying the app by hand:
    /// `UNISAFE_TEST_SAFE=<file> cargo test --release make_test_safe -- --ignored`
    /// (passwords "test1", "test2", "wipe").
    #[test]
    #[ignore]
    fn make_test_safe() {
        let path = std::env::var_os("UNISAFE_TEST_SAFE").expect("UNISAFE_TEST_SAFE");
        create(Path::new(&path), [64 * BLOCK as u64 * 16, 16 * BLOCK as u64], ["test1", "test2", "wipe"], KdfCost::STRONG, &mut |_| {}).unwrap();
    }

    fn new(dir: &Path) -> std::path::PathBuf {
        let path = dir.join("safe.bin");
        create(&path, [4 * BLOCK as u64, 2 * BLOCK as u64], ["one", "two", "wipe"], KdfCost::TEST, &mut |_| {}).unwrap();
        path
    }

    fn put(path: &Path, pw: &str, name: &str) {
        let Opened::Safe(mut fs) = open(path, pw, KdfCost::TEST, &mut |_| {}).unwrap() else { panic!() };
        let f = fs.create_file(ROOT, name).unwrap();
        fs.write(f, 0, b"secret data").unwrap();
        fs.commit().unwrap();
    }

    fn names(path: &Path, pw: &str) -> Vec<String> {
        let Opened::Safe(fs) = open(path, pw, KdfCost::TEST, &mut |_| {}).unwrap() else { panic!() };
        fs.list(ROOT).unwrap().into_iter().map(|e| e.name).collect()
    }

    #[test]
    fn sizes_are_what_was_asked() {
        let dir = tempfile::tempdir().unwrap();
        let path = new(dir.path());
        let Opened::Safe(fs) = open(&path, "one", KdfCost::TEST, &mut |_| {}).unwrap() else { panic!() };
        assert_eq!(fs.capacity_bytes(), 4 * BLOCK as u64);
        assert_eq!(std::fs::metadata(&path).unwrap().len(), file_size([4 * BLOCK as u64, 2 * BLOCK as u64]));
    }

    #[test]
    fn wrong_password_opens_nothing() {
        let dir = tempfile::tempdir().unwrap();
        assert!(matches!(open(&new(dir.path()), "nope", KdfCost::TEST, &mut |_| {}).unwrap(), Opened::Wrong));
    }

    #[test]
    fn the_wipe_password_empties_both_safes_and_all_passwords_still_work() {
        let dir = tempfile::tempdir().unwrap();
        let path = new(dir.path());
        put(&path, "one", "a.txt");
        put(&path, "two", "b.txt");
        let mut reported = 0.0;
        let Opened::Safe(fs) = open(&path, "wipe", KdfCost::TEST, &mut |p| reported = p).unwrap() else { panic!() };
        assert!(fs.list(ROOT).unwrap().is_empty(), "the wipe ends in an empty safe");
        assert_eq!(reported, 1.0);
        assert!(names(&path, "one").is_empty());
        assert!(names(&path, "two").is_empty());
        // Both safes still work after the wipe.
        put(&path, "two", "new.txt");
        assert_eq!(names(&path, "two"), ["new.txt"]);
        let bytes = std::fs::read(&path).unwrap();
        assert!(!bytes.windows(11).any(|w| w == b"secret data"));
    }

    #[test]
    fn destroying_the_file_removes_it() {
        let dir = tempfile::tempdir().unwrap();
        let path = new(dir.path());
        destroy_file(&path, &mut |_| {}).unwrap();
        assert!(!path.exists());
    }
}
