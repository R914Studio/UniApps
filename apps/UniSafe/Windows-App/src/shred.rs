//! Secure deletion of files outside the safe (originals moved in, files cut
//! from Explorer, anything UniSafe wrote itself): the contents are
//! overwritten with random data and forced to disk, the name is replaced with
//! a random one, the file is cut to nothing, and only then deleted.
//!
//! On SSDs and flash drives the drive itself may keep old copies of the data
//! elsewhere; no program can reach those (see the Help notes).

use rand::RngCore;
use std::fs::{self, OpenOptions};
use std::io::{self, Seek, SeekFrom, Write};
use std::path::Path;

/// Securely deletes one file.
pub fn delete_file(path: &Path) -> io::Result<()> {
    let meta = fs::symlink_metadata(path)?;
    if meta.file_type().is_symlink() {
        return fs::remove_file(path); // only the link itself
    }
    let mut perms = meta.permissions();
    if perms.readonly() {
        #[allow(clippy::permissions_set_readonly_false)]
        perms.set_readonly(false);
        fs::set_permissions(path, perms)?;
    }
    {
        let mut f = OpenOptions::new().write(true).open(path)?;
        let len = meta.len();
        let mut rng = crate::crypto::filler();
        let mut buf = vec![0u8; 1 << 20];
        f.seek(SeekFrom::Start(0))?;
        let mut done = 0u64;
        while done < len {
            let n = (buf.len() as u64).min(len - done) as usize;
            rng.fill_bytes(&mut buf[..n]);
            f.write_all(&buf[..n])?;
            done += n as u64;
        }
        f.sync_all()?;
        f.set_len(0)?;
        f.sync_all()?;
    }
    // A random name, so the old name doesn't linger in the folder either.
    let random: [u8; 12] = crate::crypto::random_bytes();
    let name: String = random.iter().map(|b| format!("{b:02x}")).collect();
    let target = path.with_file_name(name);
    let path = if fs::rename(path, &target).is_ok() { target } else { path.to_path_buf() };
    fs::remove_file(path)
}

/// Securely deletes a file, or a folder with everything in it.
pub fn delete_path(path: &Path) -> io::Result<()> {
    let meta = fs::symlink_metadata(path)?;
    if meta.is_dir() && !meta.file_type().is_symlink() {
        for entry in fs::read_dir(path)? {
            delete_path(&entry?.path())?;
        }
        fs::remove_dir(path)
    } else {
        delete_file(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_and_folders_are_removed() {
        let dir = tempfile::tempdir().unwrap();
        let sub = dir.path().join("sub");
        fs::create_dir(&sub).unwrap();
        fs::write(sub.join("a.txt"), b"private").unwrap();
        fs::write(dir.path().join("b.txt"), vec![1u8; 3_000_000]).unwrap();
        delete_path(&sub).unwrap();
        delete_file(&dir.path().join("b.txt")).unwrap();
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
    }
}
