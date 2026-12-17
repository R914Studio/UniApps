//! A still frame from a video, for its thumbnail.
//!
//! Windows' own decoders (Media Foundation) read the video straight from the
//! safe's drive, which decrypts in memory. The frame is kept in memory only:
//! unlike Explorer's thumbnails, nothing is written to a cache on disk.

use eframe::egui;
use std::path::Path;
use windows::core::{Interface, GUID, HSTRING};
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
use windows::Win32::System::Variant::{VT_I8, VT_UI8};

pub const VIDEO_EXTS: &[&str] = &["mp4", "m4v", "mov", "wmv", "avi", "mkv", "webm", "3gp", "mpg", "mpeg", "ts", "mts", "m2ts"];

/// Starts COM and Media Foundation on the calling thread. Call once per
/// thread before `frame`.
pub fn init() -> bool {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        MFStartup(MF_VERSION, MFSTARTUP_LITE).is_ok()
    }
}

/// A frame about a tenth of the way in (at most 3 seconds in, so short clips
/// and slow starts don't show black), as RGBA, scaled to fit `max` pixels.
pub fn frame(path: &Path, max: u32) -> Option<egui::ColorImage> {
    unsafe { frame_inner(path, max).ok().flatten() }
}

unsafe fn frame_inner(path: &Path, max: u32) -> windows::core::Result<Option<egui::ColorImage>> {
    let mut attrs: Option<IMFAttributes> = None;
    MFCreateAttributes(&mut attrs, 1)?;
    let attrs = attrs.unwrap();
    // Lets the reader convert any decoded format to RGB32.
    attrs.SetUINT32(&MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, 1)?;
    let reader = MFCreateSourceReaderFromURL(&HSTRING::from(path.as_os_str()), &attrs)?;

    let video = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
    reader.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, false)?;
    reader.SetStreamSelection(video, true)?;
    let want = MFCreateMediaType()?;
    want.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
    want.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32)?;
    reader.SetCurrentMediaType(video, None, &want)?;
    let got = reader.GetCurrentMediaType(video)?;
    let size = got.GetUINT64(&MF_MT_FRAME_SIZE)?;
    let (w, h) = ((size >> 32) as usize, (size & 0xffff_ffff) as usize);
    if w == 0 || h == 0 {
        return Ok(None);
    }

    // Seek a little way in (time is in 100 ns units).
    let duration = reader
        .GetPresentationAttribute(MF_SOURCE_READER_MEDIASOURCE.0 as u32, &MF_PD_DURATION)
        .ok()
        .and_then(|v| {
            let v = &v.Anonymous.Anonymous;
            (v.vt == VT_UI8 || v.vt == VT_I8).then(|| v.Anonymous.uhVal)
        })
        .unwrap_or(0);
    let at = (duration / 10).min(30_000_000);
    if at > 0 {
        let mut pos = PROPVARIANT::default();
        (*pos.Anonymous.Anonymous).vt = VT_I8;
        (*pos.Anonymous.Anonymous).Anonymous.hVal = at as i64;
        let _ = reader.SetCurrentPosition(&GUID::zeroed(), &pos);
    }

    for _ in 0..30 {
        let mut flags = 0u32;
        let mut sample: Option<IMFSample> = None;
        reader.ReadSample(video, 0, None, Some(&mut flags), None, Some(&mut sample))?;
        if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
            return Ok(None);
        }
        let Some(sample) = sample else { continue };
        let buf = sample.ConvertToContiguousBuffer()?;
        // Decoders pad each row (a 540-pixel row may take 544), so the row
        // length comes from the buffer itself, never from the width.
        let image = if let Ok(b2) = buf.cast::<IMF2DBuffer>() {
            let (mut scan0, mut pitch) = (std::ptr::null_mut(), 0i32);
            b2.Lock2D(&mut scan0, &mut pitch)?;
            let image = to_rgba(w, h, |y| std::slice::from_raw_parts(scan0.offset(y as isize * pitch as isize), w * 4));
            let _ = b2.Unlock2D();
            image
        } else {
            let (mut p, mut len) = (std::ptr::null_mut(), 0u32);
            buf.Lock(&mut p, None, Some(&mut len))?;
            let image = row_pitch(len as usize, w, h).and_then(|pitch| to_rgba(w, h, |y| std::slice::from_raw_parts(p.add(y * pitch), w * 4)));
            let _ = buf.Unlock();
            image
        };
        return Ok(image.map(|img| shrink(img, max)));
    }
    Ok(None)
}

/// The length of one row in a buffer of `len` bytes holding a `w` x `h`
/// RGB32 frame. Decoders pad rows (540 pixels may take 544) and may add
/// rows below (1080 becomes 1088), and the stride they report can be wrong,
/// so this finds the shortest row that splits the buffer into `h` rows or
/// a few more.
fn row_pitch(len: usize, w: usize, h: usize) -> Option<usize> {
    (w * 4..=w * 4 + 512).step_by(4).find(|&pitch| len % pitch == 0 && (h..=h + 64).contains(&(len / pitch)))
}

/// BGRX rows, top row first, to an RGBA image.
fn to_rgba<'a>(w: usize, h: usize, row: impl Fn(usize) -> &'a [u8]) -> Option<image::RgbaImage> {
    let mut out = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        for px in row(y).chunks_exact(4) {
            out.extend_from_slice(&[px[2], px[1], px[0], 255]);
        }
    }
    image::RgbaImage::from_raw(w as u32, h as u32, out)
}

fn shrink(img: image::RgbaImage, max: u32) -> egui::ColorImage {
    let img = image::DynamicImage::ImageRgba8(img).thumbnail(max, max).to_rgba8();
    egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Decodes a frame from a test clip made with ffmpeg (on the PATH, or
    /// named by the FFMPEG variable) and compares it with ffmpeg's own frame.
    /// Skipped when there is no ffmpeg.
    fn matches_ffmpeg(width: u32, height: u32) {
        let dir = tempfile::tempdir().unwrap();
        let clip = dir.path().join("clip.mp4");
        let ffmpeg = std::env::var("FFMPEG").unwrap_or_else(|_| "ffmpeg".into());
        let run = |args: &[&str], out: &Path| {
            std::process::Command::new(&ffmpeg).args(["-v", "error", "-y"]).args(args).arg(out).status().is_ok_and(|s| s.success())
        };
        let src = format!("testsrc=size={width}x{height}:rate=25:duration=2");
        if !run(&["-f", "lavfi", "-i", &src, "-pix_fmt", "yuv420p"], &clip) {
            eprintln!("ffmpeg not found; skipping");
            return;
        }
        assert!(init());
        let img = frame(&clip, 320).expect("a frame");
        let [w, h] = img.size;
        assert_eq!(w.max(h), 320);
        assert_eq!((w as u32 * height).abs_diff(h as u32 * width) <= width.max(height), true, "aspect ratio kept");
        let raw = dir.path().join("ref.rgba");
        let clip_s = clip.to_string_lossy().into_owned();
        let scale = format!("scale={w}:{h}");
        assert!(run(&["-ss", "0.2", "-i", &clip_s, "-frames:v", "1", "-vf", &scale, "-f", "rawvideo", "-pix_fmt", "rgba"], &raw));
        let want = std::fs::read(&raw).unwrap();
        let got: Vec<u8> = img.pixels.iter().flat_map(|p| p.to_array()).collect();
        assert_eq!(want.len(), got.len());
        // Skewed or swapped rows differ wildly; small differences come from
        // scaling and the moving parts of the test picture.
        let diff = want.iter().zip(&got).map(|(a, b)| a.abs_diff(*b) as u64).sum::<u64>() / want.len() as u64;
        assert!(diff < 20, "frame differs from ffmpeg's (average {diff})");
    }

    #[test]
    fn finds_padded_rows() {
        assert_eq!(row_pitch(544 * 4 * 960, 540, 960), Some(544 * 4));
        assert_eq!(row_pitch(1920 * 4 * 1088, 1920, 1080), Some(1920 * 4));
        assert_eq!(row_pitch(320 * 4 * 240, 320, 240), Some(320 * 4));
        assert_eq!(row_pitch(1000, 320, 240), None);
    }

    /// A phone video: the decoder pads each 540-pixel row.
    #[test]
    fn reads_a_portrait_phone_video() {
        matches_ffmpeg(540, 960);
    }

    /// 1080p: the decoder pads the height to 1088.
    #[test]
    fn reads_a_1080p_video() {
        matches_ffmpeg(1920, 1080);
    }
}
