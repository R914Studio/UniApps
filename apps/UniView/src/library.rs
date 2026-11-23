//! Folder scanning: which files are images, and in which order we walk them.
//! Order is fixed natural filename order (`img2` before `img10`), like Explorer.

use std::path::{Path, PathBuf};

pub const EXTENSIONS: &[&str] = &[
    "jpg", "jpeg", "jpe", "jfif", "png", "apng", "gif", "webp", "bmp", "dib", "ico", "cur", "tif",
    "tiff", "tga", "pnm", "pbm", "pgm", "ppm", "pam", "qoi", "dds", "hdr", "exr", "ff", "svg",
    "svgz",
];

pub fn is_supported(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| EXTENSIONS.iter().any(|x| x.eq_ignore_ascii_case(e)))
}

/// All supported image files directly inside `dir`, in natural order.
pub fn scan_dir(dir: &Path) -> Vec<PathBuf> {
    let Ok(read) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut files: Vec<PathBuf> = read
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .map(|e| e.path())
        .filter(|p| is_supported(p))
        .collect();
    files.sort_by(|a, b| natord::compare_ignore_case(&file_name(a), &file_name(b)));
    files
}

pub fn file_name(path: &Path) -> String {
    path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}
