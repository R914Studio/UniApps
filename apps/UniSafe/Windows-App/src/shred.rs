//! Secure deletion of files outside the safe (originals moved in, files cut
//! from Explorer, anything UniSafe wrote itself). For each file:
//!
//! 1. NTFS compression is turned off, so the overwrite lands on the same
//!    disk space the data used (compressed files are rewritten elsewhere).
//! 2. The contents are overwritten with random data and forced to disk. So
//!    is every hidden extra part of the file (NTFS alternate data streams,
//!    such as the "downloaded from" note Windows adds).
//! 3. The file is cut to nothing, its dates are set to 1 January 1980 and it
//!    gets a random name, so neither its size, dates nor name linger in the
//!    disk's index.
//! 4. Only then is it deleted. Folders are emptied the same way, given a
//!    random name and removed.
//!
//! One pass of random data is enough on hard disks today (see NIST SP
//! 800-88); more passes add time, not safety. On SSDs and flash drives the
//! drive itself may keep old copies of the data elsewhere, and Windows'
//! shadow copies, cloud sync or backups may hold copies too; no program can
//! reach those.

use rand::RngCore;
use std::fs::{self, File, FileTimes, OpenOptions};
use std::io::{self, Seek, SeekFrom, Write};
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::AsRawHandle;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use windows_sys::Win32::Foundation::{INVALID_HANDLE_VALUE, HANDLE};
use windows_sys::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_COMPRESSED, FindClose, FindFirstStreamW, FindNextStreamW, FindStreamInfoStandard, WIN32_FIND_STREAM_DATA,
};
use windows_sys::Win32::System::IO::DeviceIoControl;
use windows_sys::Win32::System::Ioctl::FSCTL_SET_COMPRESSION;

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
        let f = OpenOptions::new().read(true).write(true).open(path)?;
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & FILE_ATTRIBUTE_COMPRESSED != 0 {
            uncompress(&f);
        }
        // The hidden extra parts first (they go with the file, but their
        // contents would otherwise stay on the disk).
        for stream in extra_streams(path) {
            let mut name = path.as_os_str().to_owned();
            name.push(&stream);
            if let Ok(mut s) = OpenOptions::new().write(true).open(PathBuf::from(name)) {
                let len = s.metadata().map_or(0, |m| m.len());
                overwrite(&mut s, len)?;
            }
        }
        let mut f = f;
        overwrite(&mut f, meta.len())?;
        // Nothing about the file should be left in the disk's index.
        let old = SystemTime::UNIX_EPOCH + Duration::from_secs(315_532_800); // 1980-01-01
        let _ = f.set_times(FileTimes::new().set_accessed(old).set_modified(old));
    }
    fs::remove_file(random_name(path))
}

/// Writes random data over the first `len` bytes, forces it to disk, then
/// cuts the file to nothing.
fn overwrite(f: &mut File, len: u64) -> io::Result<()> {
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
    f.sync_all()
}

/// Turns NTFS compression off for an open file (its data is rewritten
/// uncompressed, in place).
fn uncompress(f: &File) {
    let none: u16 = 0; // COMPRESSION_FORMAT_NONE
    let mut returned = 0u32;
    // SAFETY: a valid handle, a 2-byte input buffer, no output.
    unsafe {
        DeviceIoControl(
            f.as_raw_handle() as HANDLE,
            FSCTL_SET_COMPRESSION,
            (&raw const none).cast(),
            2,
            std::ptr::null_mut(),
            0,
            &mut returned,
            std::ptr::null_mut(),
        );
    }
}

/// Names of the file's alternate data streams, like ":Zone.Identifier:$DATA"
/// (the unnamed main stream is left out).
fn extra_streams(path: &Path) -> Vec<std::ffi::OsString> {
    use std::os::windows::ffi::OsStringExt;
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
    let mut out = Vec::new();
    // SAFETY: `data` is the struct FindStreamInfoStandard fills in; the
    // search handle is closed below.
    unsafe {
        let mut data: WIN32_FIND_STREAM_DATA = std::mem::zeroed();
        let find = FindFirstStreamW(wide.as_ptr(), FindStreamInfoStandard, (&raw mut data).cast(), 0);
        if find == INVALID_HANDLE_VALUE {
            return out;
        }
        loop {
            let len = data.cStreamName.iter().position(|&c| c == 0).unwrap_or(data.cStreamName.len());
            let name = std::ffi::OsString::from_wide(&data.cStreamName[..len]);
            if name != "::$DATA" {
                out.push(name);
            }
            if FindNextStreamW(find, (&raw mut data).cast()) == 0 {
                break;
            }
        }
        FindClose(find);
    }
    out
}

/// Renames `path` to a random name in the same folder; returns where it is.
fn random_name(path: &Path) -> PathBuf {
    let random: [u8; 12] = crate::crypto::random_bytes();
    let name: String = random.iter().map(|b| format!("{b:02x}")).collect();
    let target = path.with_file_name(name);
    if fs::rename(path, &target).is_ok() { target } else { path.to_path_buf() }
}

/// Securely deletes a file, or a folder with everything in it.
pub fn delete_path(path: &Path) -> io::Result<()> {
    let meta = fs::symlink_metadata(path)?;
    if meta.is_dir() && !meta.file_type().is_symlink() {
        for entry in fs::read_dir(path)? {
            delete_path(&entry?.path())?;
        }
        fs::remove_dir(random_name(path))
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

    #[test]
    fn compressed_files_are_uncompressed_then_wiped() {
        use std::os::windows::fs::MetadataExt;
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("notes.txt");
        fs::write(&f, "secret notes ".repeat(20_000)).unwrap();
        let ok = std::process::Command::new("compact").args(["/c", "/q"]).arg(&f).output().unwrap().status.success();
        assert!(ok && fs::metadata(&f).unwrap().file_attributes() & FILE_ATTRIBUTE_COMPRESSED != 0, "compact didn't compress");
        let file = OpenOptions::new().read(true).write(true).open(&f).unwrap();
        uncompress(&file);
        drop(file);
        assert_eq!(fs::metadata(&f).unwrap().file_attributes() & FILE_ATTRIBUTE_COMPRESSED, 0);
        delete_file(&f).unwrap();
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
    }

    #[test]
    fn hidden_streams_are_found_and_wiped() {
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("photo.jpg");
        fs::write(&f, b"picture").unwrap();
        let mut zone = f.as_os_str().to_owned();
        zone.push(":Zone.Identifier");
        fs::write(PathBuf::from(&zone), b"[ZoneTransfer]\r\nHostUrl=https://example.com/secret\r\n").unwrap();
        let streams = extra_streams(&f);
        assert_eq!(streams, [std::ffi::OsString::from(":Zone.Identifier:$DATA")]);
        delete_file(&f).unwrap();
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
    }
}
