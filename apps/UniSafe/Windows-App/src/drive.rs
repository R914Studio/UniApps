//! The open safe as a drive letter (WinFsp): any program can open files from
//! the safe and save into it. Data is decrypted and encrypted in memory as it
//! is read and written; nothing is stored on disk in plain form.

use crate::fs::{Fs, FsError, Id, Node, ROOT};
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use windows::Win32::Foundation::{
    STATUS_ACCESS_DENIED, STATUS_DIRECTORY_NOT_EMPTY, STATUS_DISK_FULL, STATUS_END_OF_FILE, STATUS_FILE_IS_A_DIRECTORY,
    STATUS_NOT_A_DIRECTORY, STATUS_OBJECT_NAME_COLLISION, STATUS_OBJECT_NAME_INVALID,
    STATUS_OBJECT_NAME_NOT_FOUND, STATUS_OBJECT_PATH_NOT_FOUND,
};
use winfsp::filesystem::{
    DirBuffer, DirInfo, DirMarker, FileInfo, FileSecurity, FileSystemContext, OpenFileInfo, VolumeInfo, WideNameInfo,
};
use winfsp::host::{FileSystemHost, VolumeParams};
use winfsp::{FspError, U16CStr};

const FILE_DIRECTORY_FILE: u32 = 0x0000_0001;
const FILE_ATTRIBUTE_DIRECTORY: u32 = 0x10;
const FILE_ATTRIBUTE_NORMAL: u32 = 0x80;
const CLEANUP_DELETE: u32 = 0x01;
/// Everyone may use the files on the drive (it only exists while the safe is
/// open, for the person who opened it).
const SDDL: &str = "O:BAG:BAD:P(A;;FA;;;SY)(A;;FA;;;BA)(A;;FA;;;WD)";
/// 100 ns intervals between 1601-01-01 and 1970-01-01.
const EPOCH_DIFF: i64 = 11_644_473_600;

fn filetime(unix: i64) -> u64 {
    ((unix + EPOCH_DIFF).max(0) as u64) * 10_000_000
}

fn unix_from(filetime: u64) -> i64 {
    (filetime / 10_000_000) as i64 - EPOCH_DIFF
}

fn err(e: FsError) -> FspError {
    match e {
        FsError::NotFound => STATUS_OBJECT_NAME_NOT_FOUND.into(),
        FsError::Exists => STATUS_OBJECT_NAME_COLLISION.into(),
        FsError::NotEmpty => STATUS_DIRECTORY_NOT_EMPTY.into(),
        FsError::NotADir => STATUS_NOT_A_DIRECTORY.into(),
        FsError::IsADir => STATUS_FILE_IS_A_DIRECTORY.into(),
        FsError::Full => STATUS_DISK_FULL.into(),
        FsError::BadName => STATUS_OBJECT_NAME_INVALID.into(),
        FsError::Io(e) => e.into(),
    }
}

/// What the drive keeps for each open file or folder.
pub struct Handle {
    id: Id,
    dir: bool,
    buffer: DirBuffer,
}

struct SafeDrive {
    fs: Arc<Mutex<Fs>>,
    security: Vec<u8>,
    /// Files (not folders) open in other programs.
    open_files: Arc<AtomicUsize>,
}

fn fill(info: &mut FileInfo, n: &Node) {
    info.file_attributes = if n.dir { FILE_ATTRIBUTE_DIRECTORY } else { FILE_ATTRIBUTE_NORMAL };
    info.reparse_tag = 0;
    info.file_size = if n.dir { 0 } else { n.size };
    info.allocation_size = info.file_size.div_ceil(4096) * 4096;
    info.creation_time = filetime(n.created);
    info.last_access_time = filetime(n.modified);
    info.last_write_time = filetime(n.modified);
    info.change_time = filetime(n.modified);
    info.index_number = 0;
    info.hard_links = 0;
    info.ea_size = 0;
}

fn path(name: &U16CStr) -> String {
    name.to_string_lossy()
}

/// Splits `\a\b\c` into (`\a\b`, `c`).
fn split(p: &str) -> (&str, &str) {
    match p.rfind('\\') {
        Some(i) => (&p[..i], &p[i + 1..]),
        None => ("", p),
    }
}

impl SafeDrive {
    fn lookup(&self, name: &U16CStr) -> winfsp::Result<(Id, Node)> {
        let f = self.fs.lock().unwrap();
        let id = f.resolve(&path(name)).ok_or(FspError::from(STATUS_OBJECT_NAME_NOT_FOUND))?;
        Ok((id, f.node(id).map_err(err)?.clone()))
    }

    fn handle(&self, id: Id, dir: bool) -> Handle {
        if !dir {
            self.open_files.fetch_add(1, Ordering::Relaxed);
        }
        Handle { id, dir, buffer: DirBuffer::new() }
    }

    fn info(&self, id: Id, out: &mut FileInfo) -> winfsp::Result<()> {
        let f = self.fs.lock().unwrap();
        fill(out, f.node(id).map_err(err)?);
        Ok(())
    }

    fn copy_security(&self, out: Option<&mut [c_void]>) -> u64 {
        if let Some(buf) = out {
            if buf.len() >= self.security.len() {
                unsafe { std::ptr::copy_nonoverlapping(self.security.as_ptr(), buf.as_mut_ptr() as *mut u8, self.security.len()) };
            }
        }
        self.security.len() as u64
    }
}

impl FileSystemContext for SafeDrive {
    type FileContext = Handle;

    fn get_security_by_name(
        &self,
        file_name: &U16CStr,
        security_descriptor: Option<&mut [c_void]>,
        _reparse: impl FnOnce(&U16CStr) -> Option<FileSecurity>,
    ) -> winfsp::Result<FileSecurity> {
        let (_, n) = self.lookup(file_name)?;
        Ok(FileSecurity {
            reparse: false,
            sz_security_descriptor: self.copy_security(security_descriptor),
            attributes: if n.dir { FILE_ATTRIBUTE_DIRECTORY } else { FILE_ATTRIBUTE_NORMAL },
        })
    }

    fn open(&self, file_name: &U16CStr, _create_options: u32, _access: u32, file_info: &mut OpenFileInfo) -> winfsp::Result<Handle> {
        let (id, n) = self.lookup(file_name)?;
        fill(file_info.as_mut(), &n);
        Ok(self.handle(id, n.dir))
    }

    fn close(&self, context: Handle) {
        if !context.dir {
            self.open_files.fetch_sub(1, Ordering::Relaxed);
        }
    }

    fn create(
        &self,
        file_name: &U16CStr,
        create_options: u32,
        _access: u32,
        _attributes: u32,
        _security: Option<&[c_void]>,
        _allocation_size: u64,
        _extra: Option<&[u8]>,
        _extra_is_reparse: bool,
        file_info: &mut OpenFileInfo,
    ) -> winfsp::Result<Handle> {
        let p = path(file_name);
        let (parent_path, name) = split(&p);
        let mut f = self.fs.lock().unwrap();
        let parent = f.resolve(parent_path).ok_or(FspError::from(STATUS_OBJECT_PATH_NOT_FOUND))?;
        let dir = create_options & FILE_DIRECTORY_FILE != 0;
        let id = if dir { f.mkdir(parent, name) } else { f.create_file(parent, name) }.map_err(err)?;
        fill(file_info.as_mut(), f.node(id).map_err(err)?);
        drop(f);
        Ok(self.handle(id, dir))
    }

    fn cleanup(&self, context: &Handle, _file_name: Option<&U16CStr>, flags: u32) {
        if flags & CLEANUP_DELETE != 0 {
            let mut f = self.fs.lock().unwrap();
            let _ = f.remove(context.id);
            let _ = f.commit();
        }
    }

    fn flush(&self, context: Option<&Handle>, file_info: &mut FileInfo) -> winfsp::Result<()> {
        let mut f = self.fs.lock().unwrap();
        f.commit().map_err(err)?;
        if let Some(c) = context {
            fill(file_info, f.node(c.id).map_err(err)?);
        }
        Ok(())
    }

    fn get_file_info(&self, context: &Handle, file_info: &mut FileInfo) -> winfsp::Result<()> {
        self.info(context.id, file_info)
    }

    fn get_security(&self, _context: &Handle, security_descriptor: Option<&mut [c_void]>) -> winfsp::Result<u64> {
        Ok(self.copy_security(security_descriptor))
    }

    fn overwrite(
        &self,
        context: &Handle,
        _attributes: u32,
        _replace: bool,
        _allocation_size: u64,
        _extra: Option<&[u8]>,
        file_info: &mut FileInfo,
    ) -> winfsp::Result<()> {
        let mut f = self.fs.lock().unwrap();
        f.set_size(context.id, 0).map_err(err)?;
        fill(file_info, f.node(context.id).map_err(err)?);
        Ok(())
    }

    fn read_directory(&self, context: &Handle, _pattern: Option<&U16CStr>, marker: DirMarker, buffer: &mut [u8]) -> winfsp::Result<u32> {
        if let Ok(lock) = context.buffer.acquire(marker.is_none(), None) {
            let f = self.fs.lock().unwrap();
            let mut entries: Vec<(String, Node)> = Vec::new();
            if context.id != ROOT {
                let me = f.node(context.id).map_err(err)?.clone();
                let parent = f.node(me.parent).map_err(err)?.clone();
                entries.push((".".into(), me));
                entries.push(("..".into(), parent));
            }
            for e in f.list(context.id).map_err(err)? {
                entries.push((e.name.clone(), f.node(e.id).map_err(err)?.clone()));
            }
            drop(f);
            for (name, node) in entries {
                let mut info: DirInfo<255> = DirInfo::new();
                fill(info.file_info_mut(), &node);
                info.set_name(name)?;
                lock.write(&mut info)?;
            }
        }
        Ok(context.buffer.read(marker, buffer))
    }

    fn rename(&self, context: &Handle, _file_name: &U16CStr, new_file_name: &U16CStr, replace_if_exists: bool) -> winfsp::Result<()> {
        let p = path(new_file_name);
        let (parent_path, name) = split(&p);
        let mut f = self.fs.lock().unwrap();
        let parent = f.resolve(parent_path).ok_or(FspError::from(STATUS_OBJECT_PATH_NOT_FOUND))?;
        f.rename(context.id, parent, name, replace_if_exists).map_err(|e| match e {
            FsError::Exists if replace_if_exists => FspError::from(STATUS_ACCESS_DENIED),
            e => err(e),
        })
    }

    fn set_basic_info(
        &self,
        context: &Handle,
        _attributes: u32,
        creation_time: u64,
        _last_access_time: u64,
        last_write_time: u64,
        _last_change_time: u64,
        file_info: &mut FileInfo,
    ) -> winfsp::Result<()> {
        let mut f = self.fs.lock().unwrap();
        let created = (creation_time != 0).then(|| unix_from(creation_time));
        let modified = (last_write_time != 0).then(|| unix_from(last_write_time));
        f.set_times(context.id, created, modified).map_err(err)?;
        fill(file_info, f.node(context.id).map_err(err)?);
        Ok(())
    }

    fn set_delete(&self, context: &Handle, _file_name: &U16CStr, delete_file: bool) -> winfsp::Result<()> {
        if delete_file && context.dir {
            let f = self.fs.lock().unwrap();
            if !f.list(context.id).map_err(err)?.is_empty() {
                return Err(STATUS_DIRECTORY_NOT_EMPTY.into());
            }
        }
        Ok(())
    }

    fn set_file_size(&self, context: &Handle, new_size: u64, set_allocation_size: bool, file_info: &mut FileInfo) -> winfsp::Result<()> {
        let mut f = self.fs.lock().unwrap();
        let size = f.node(context.id).map_err(err)?.size;
        if !set_allocation_size || new_size < size {
            f.set_size(context.id, new_size).map_err(err)?;
        }
        fill(file_info, f.node(context.id).map_err(err)?);
        Ok(())
    }

    fn read(&self, context: &Handle, buffer: &mut [u8], offset: u64) -> winfsp::Result<u32> {
        let mut f = self.fs.lock().unwrap();
        if offset >= f.node(context.id).map_err(err)?.size {
            return Err(STATUS_END_OF_FILE.into());
        }
        Ok(f.read(context.id, offset, buffer).map_err(err)? as u32)
    }

    fn write(
        &self,
        context: &Handle,
        buffer: &[u8],
        offset: u64,
        write_to_eof: bool,
        constrained_io: bool,
        file_info: &mut FileInfo,
    ) -> winfsp::Result<u32> {
        let mut f = self.fs.lock().unwrap();
        let size = f.node(context.id).map_err(err)?.size;
        let offset = if write_to_eof { size } else { offset };
        let mut len = buffer.len();
        if constrained_io {
            if offset >= size {
                fill(file_info, f.node(context.id).map_err(err)?);
                return Ok(0);
            }
            len = len.min((size - offset) as usize);
        }
        f.write(context.id, offset, &buffer[..len]).map_err(err)?;
        fill(file_info, f.node(context.id).map_err(err)?);
        Ok(len as u32)
    }

    fn get_volume_info(&self, out: &mut VolumeInfo) -> winfsp::Result<()> {
        let f = self.fs.lock().unwrap();
        out.total_size = f.capacity_bytes();
        out.free_size = f.free_bytes();
        out.set_volume_label("UniSafe");
        Ok(())
    }
}

/// The drive while it's mounted.
pub struct Drive {
    host: FileSystemHost<SafeDrive>,
    pub letter: char,
    open_files: Arc<AtomicUsize>,
    stopped: AtomicBool,
}

// The host is only touched from the thread that owns the Drive.
unsafe impl Send for Drive {}

fn security_descriptor() -> Option<Vec<u8>> {
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{LocalFree, HLOCAL};
    use windows::Win32::Security::Authorization::{ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1};
    use windows::Win32::Security::PSECURITY_DESCRIPTOR;
    let wide: Vec<u16> = SDDL.encode_utf16().chain(std::iter::once(0)).collect();
    let mut sd = PSECURITY_DESCRIPTOR::default();
    let mut len = 0u32;
    unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(PCWSTR(wide.as_ptr()), SDDL_REVISION_1, &mut sd, Some(&mut len)).ok()?;
        let bytes = std::slice::from_raw_parts(sd.0 as *const u8, len as usize).to_vec();
        let _ = LocalFree(Some(HLOCAL(sd.0)));
        Some(bytes)
    }
}

/// The first free drive letter from S: onwards (then from D:).
fn free_letter() -> Option<char> {
    let used = unsafe { windows::Win32::Storage::FileSystem::GetLogicalDrives() };
    let free = |c: char| used & (1 << (c as u32 - 'A' as u32)) == 0;
    ('S'..='Z').chain('D'..'S').find(|&c| free(c))
}

impl Drive {
    /// Shows the open safe as a drive letter.
    pub fn mount(fs: Arc<Mutex<Fs>>) -> Result<Drive, String> {
        winfsp::winfsp_init().map_err(|_| "The WinFsp driver isn't installed, so the safe can't appear as a drive.".to_string())?;
        let letter = free_letter().ok_or("No free drive letter.")?;
        let security = security_descriptor().ok_or("Couldn't set up the drive's permissions.")?;
        let open_files = Arc::new(AtomicUsize::new(0));
        let ctx = SafeDrive { fs, security, open_files: open_files.clone() };
        let mut params = VolumeParams::new();
        params
            .sector_size(4096)
            .sectors_per_allocation_unit(1)
            .max_component_length(255)
            .volume_creation_time(filetime(crate::fs::now()))
            .volume_serial_number(0x5AFE_0001)
            .file_info_timeout(1000)
            .case_sensitive_search(false)
            .case_preserved_names(true)
            .unicode_on_disk(true)
            .persistent_acls(true)
            .post_cleanup_when_modified_only(true)
            .filesystem_name("UniSafe");
        let mut host: FileSystemHost<SafeDrive> = FileSystemHost::new(params, ctx).map_err(|e| format!("The drive couldn't be created: {e}"))?;
        host.mount(format!("{letter}:")).map_err(|e| format!("The drive couldn't be mounted: {e}"))?;
        host.start().map_err(|e| format!("The drive couldn't be started: {e}"))?;
        Ok(Drive { host, letter, open_files, stopped: AtomicBool::new(false) })
    }

    /// Files from the safe still open in other programs.
    pub fn open_files(&self) -> usize {
        self.open_files.load(Ordering::Relaxed)
    }

    /// Removes the drive letter.
    pub fn unmount(&mut self) {
        if !self.stopped.swap(true, Ordering::Relaxed) {
            self.host.stop();
            self.host.unmount();
        }
    }
}

impl Drop for Drive {
    fn drop(&mut self) {
        self.unmount();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_and_paths_convert() {
        assert_eq!(unix_from(filetime(1_700_000_000)), 1_700_000_000);
        assert_eq!(split("\\a\\b\\c.txt"), ("\\a\\b", "c.txt"));
        assert_eq!(split("\\c.txt"), ("", "c.txt"));
        assert!(security_descriptor().is_some_and(|sd| sd.len() > 20));
    }
}

/// Mounts a real drive from a temporary safe and uses it like any program
/// would. Needs WinFsp installed. Run with:
/// cargo test drive_works -- --ignored --nocapture
#[cfg(test)]
#[test]
#[ignore]
fn drive_works_for_ordinary_programs() {
    use crate::crypto::KdfCost;
    use crate::safe::{self, Opened};
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("test.safe");
    safe::create(&path, [8 << 20, 4 << 20], ["one", "two", "wipe"], KdfCost::TEST, &mut |_| {}).unwrap();
    let Opened::Safe(fs) = safe::open(&path, "one", KdfCost::TEST, &mut |_| {}).unwrap() else { panic!() };
    let fs = Arc::new(Mutex::new(fs));
    let mut drive = Drive::mount(fs.clone()).expect("mount");
    let root = std::path::PathBuf::from(format!("{}:\\", drive.letter));
    println!("mounted as {}", root.display());

    std::fs::create_dir(root.join("Docs")).unwrap();
    let content: Vec<u8> = (0..300_000u32).map(|i| (i % 251) as u8).collect();
    std::fs::write(root.join("Docs").join("report.bin"), &content).unwrap();
    assert_eq!(std::fs::read(root.join("Docs").join("report.bin")).unwrap(), content);
    let names: Vec<String> = std::fs::read_dir(root.join("Docs")).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    assert_eq!(names, ["report.bin"]);
    std::fs::rename(root.join("Docs").join("report.bin"), root.join("moved.bin")).unwrap();
    std::fs::write(root.join("note.txt"), b"hello").unwrap();
    std::fs::remove_file(root.join("note.txt")).unwrap();
    let free_space = crate::app::disk_free(&root).unwrap();
    println!("free on the drive: {free_space}");

    drive.unmount();
    let f = fs.lock().unwrap();
    let moved = f.resolve("moved.bin").expect("the file is in the safe");
    assert_eq!(f.node(moved).unwrap().size, content.len() as u64);
    assert!(f.resolve("note.txt").is_none(), "the deleted file is gone");
    assert!(f.resolve("Docs").is_some());
    println!("drive test passed");
}
