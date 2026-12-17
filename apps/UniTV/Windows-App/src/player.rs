//! Video player: hosts an mpv process inside a native child window that is
//! kept aligned with the player area of the egui UI.

use crate::relay::{can_relay, Relay};
use eframe::egui::Rect;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use serde_json::Value;
use std::io::{BufRead, BufReader, Write};
use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;
use crate::config::Picture;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, HWND};
use windows_sys::Win32::Graphics::Gdi::{
    CombineRgn, CreateRectRgn, CreateRoundRectRgn, DeleteObject, SetWindowRgn, RGN_DIFF,
};
use windows_sys::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
    SetInformationJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
    JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, GetWindowLongPtrW, SetWindowLongPtrW, SetWindowPos,
    ShowWindow, GWL_STYLE, SWP_NOACTIVATE, SWP_NOZORDER, SWP_SHOWWINDOW, SW_HIDE, WS_CHILD,
    WS_CLIPCHILDREN, WS_CLIPSIBLINGS,
};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const SS_BLACKRECT: u32 = 0x4;
// With --cache-on-disk the video itself goes to a file and mpv's byte limits
// only count its in-memory packet index, so these size that index. How far
// back you can seek is set through the limit once the index rate is known.
const INITIAL_INDEX_BYTES: u64 = 256 * 1024 * 1024;
const MIN_INDEX_BYTES: f64 = 4.0 * 1024.0 * 1024.0;
const MAX_INDEX_BYTES: f64 = 1024.0 * 1024.0 * 1024.0;
/// mpv never shrinks the cache file, so after recording this many timeshift
/// windows on one channel the stream is reopened (only while watching live).
const MAX_RECORDED_WINDOWS: f64 = 3.0;
/// Shortest time between two size changes of the video window.
pub const RESIZE_GAP: Duration = Duration::from_millis(80);

/// Where playback is. Live: what the timeshift buffer holds, in stream
/// timestamps. Movies and episodes: 0 to the duration.
#[derive(Clone, Copy, Debug)]
pub struct Timeline {
    pub pos: f64,
    /// Oldest buffered moment (0 for movies).
    pub start: f64,
    /// Newest buffered moment (live), or the duration.
    pub end: f64,
    pub paused: bool,
}

/// How to play a stream.
#[derive(Clone, Debug)]
pub struct PlayOpts {
    pub volume: f32,
    pub muted: bool,
    /// Show the stream's captions.
    pub captions: bool,
    /// Live: minutes kept on disk for rewinding (0 = off).
    pub timeshift_minutes: u32,
    /// A movie, episode or catch-up recording: it has a length and can be
    /// seeked anywhere, and it ends.
    pub vod: bool,
    /// Start this many seconds in (movies being resumed).
    pub start_secs: f64,
    pub picture: Picture,
    /// Height in pixels the AI upscaling enlarges to (the screen's, max 4K).
    pub target_height: u32,
}

/// mpv's add-ons for the picture settings, written next to the timeshift
/// caches: a script (AI upscaling, RTX HDR, deinterlacing) and a shader
/// (sharpness). Returns (script, shader).
fn picture_files() -> Option<&'static (PathBuf, PathBuf)> {
    static FILES: std::sync::OnceLock<Option<(PathBuf, PathBuf)>> = std::sync::OnceLock::new();
    FILES
        .get_or_init(|| {
            let dir = std::env::temp_dir().join("UNITV-mpv");
            std::fs::create_dir_all(&dir).ok()?;
            let script = dir.join("unitv.lua");
            let shader = dir.join("sharpen.glsl");
            std::fs::write(&script, include_str!("mpv/unitv.lua")).ok()?;
            std::fs::write(&shader, include_str!("mpv/sharpen.glsl")).ok()?;
            Some((script, shader))
        })
        .as_ref()
}

fn yes(on: bool) -> &'static str {
    if on { "yes" } else { "no" }
}

/// The picture settings as mpv properties.
fn picture_props(p: &Picture) -> Vec<(&'static str, String)> {
    let scaler = if p.hq_scaling { "ewa_lanczossharp" } else { "lanczos" };
    vec![
        ("brightness", format!("{:.0}", p.brightness)),
        ("contrast", format!("{:.0}", p.contrast)),
        ("saturation", format!("{:.0}", p.saturation)),
        ("gamma", format!("{:.0}", p.gamma)),
        ("deband", yes(p.deband).into()),
        ("scale", scaler.into()),
        ("cscale", scaler.into()),
        ("interpolation", yes(p.smooth_motion).into()),
        ("video-sync", if p.smooth_motion { "display-resample" } else { "audio" }.into()),
        ("glsl-shader-opts", format!("sharpness={:.2}", p.sharpness / 100.0)),
        ("target-colorspace-hint", if p.rtx_hdr { "yes" } else { "auto" }.into()),
    ]
}

/// How mpv ended on its own.
pub struct Exit {
    pub message: String,
    /// mpv could not open the stream at all, so it didn't drop mid-playback.
    pub never_opened: bool,
    /// Played to the end (movies and episodes).
    pub ended: bool,
}

/// Folder holding all timeshift caches; every run uses its own subfolder.
fn cache_root() -> PathBuf {
    std::env::temp_dir().join("UNITV-timeshift")
}

/// Delete caches left behind by earlier runs (e.g. after a crash).
pub fn remove_stale_caches() {
    let Ok(entries) = std::fs::read_dir(cache_root()) else { return };
    for entry in entries.flatten() {
        // Folders still in use by another running copy fail to delete; that's fine.
        let _ = std::fs::remove_dir_all(entry.path());
    }
}

/// Windows job that kills mpv when this process ends, even by crashing or being
/// force-closed. Windows then frees the recording, which mpv holds as a file
/// that disappears along with its last open handle.
struct KillOnExit(HANDLE);

impl KillOnExit {
    fn new() -> Self {
        // SAFETY: the job is ours and `info` is a valid, fully initialised struct.
        unsafe {
            let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
            let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
            info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            SetInformationJobObject(
                job,
                JobObjectExtendedLimitInformation,
                (&raw const info).cast(),
                size_of_val(&info) as u32,
            );
            Self(job)
        }
    }

    fn add(&self, child: &Child) {
        // SAFETY: both handles are valid for the duration of the call. A null
        // job (creation failed) just makes this fail, and mpv runs regardless.
        unsafe { AssignProcessToJobObject(self.0, child.as_raw_handle()) };
    }
}

impl Drop for KillOnExit {
    fn drop(&mut self) {
        // SAFETY: the handle is ours and not used after this.
        unsafe { CloseHandle(self.0) };
    }
}

pub struct Player {
    host: HWND,
    job: KillOnExit,
    child: Option<Child>,
    relay: Option<Relay>,
    ipc_path: String,
    bounds: Option<[i32; 4]>,
    /// When the video window last changed size (resizes are spaced out).
    last_resize: Option<Instant>,
    visible: bool,
    cache_dir: PathBuf,
    timeline: Arc<Mutex<Option<Timeline>>>,
    monitor_stop: Arc<AtomicBool>,
    /// Timeshift window in seconds (0 = off) for the current stream.
    timeshift_secs: f64,
    /// The current stream is a movie / episode / recording.
    vod: bool,
    /// Shape of the video window (host size, corner radius, round bottom too, holes), see `set_cutouts`.
    cutouts: Option<(i32, i32, i32, bool, Vec<[i32; 4]>)>,
}

impl Player {
    pub fn attach(frame: &eframe::Frame) -> Result<Self, String> {
        let handle = frame.window_handle().map_err(|e| e.to_string())?;
        let RawWindowHandle::Win32(h) = handle.as_raw() else {
            return Err("Unsupported window type".into());
        };
        let parent = h.hwnd.get() as HWND;
        let class: Vec<u16> = "STATIC\0".encode_utf16().collect();
        // SAFETY: plain Win32 calls on a valid top-level window handle.
        let host = unsafe {
            let style = GetWindowLongPtrW(parent, GWL_STYLE);
            SetWindowLongPtrW(parent, GWL_STYLE, style | WS_CLIPCHILDREN as isize);
            CreateWindowExW(
                0,
                class.as_ptr(),
                std::ptr::null(),
                WS_CHILD | WS_CLIPSIBLINGS | SS_BLACKRECT,
                0,
                0,
                16,
                9,
                parent,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null(),
            )
        };
        if host.is_null() {
            return Err("Could not create the video window".into());
        }
        Ok(Self {
            host,
            job: KillOnExit::new(),
            child: None,
            relay: None,
            ipc_path: format!(r"\\.\pipe\unitv-mpv-{}", std::process::id()),
            bounds: None,
            last_resize: None,
            visible: false,
            cache_dir: cache_root().join(std::process::id().to_string()),
            timeline: Arc::new(Mutex::new(None)),
            monitor_stop: Arc::new(AtomicBool::new(false)),
            timeshift_secs: 0.0,
            vod: false,
            cutouts: None,
        })
    }

    pub fn is_playing(&self) -> bool {
        self.child.is_some()
    }

    /// The stream dropped and is being redialled while mpv keeps its buffer.
    pub fn stream_lost(&self) -> bool {
        self.relay.as_ref().is_some_and(Relay::stream_lost)
    }

    /// Timeshift window of the current stream in seconds (0 when off).
    pub fn timeshift_secs(&self) -> f64 {
        self.timeshift_secs
    }

    pub fn is_vod(&self) -> bool {
        self.vod
    }

    pub fn timeline(&self) -> Option<Timeline> {
        *self.timeline.lock().unwrap()
    }

    pub fn play(&mut self, url: &str, title: &str, opts: PlayOpts) -> Result<(), String> {
        self.stop();
        let PlayOpts { volume, muted, captions, timeshift_minutes, vod, start_secs, picture, target_height } = opts;
        let relay = (!vod && can_relay(url)).then(|| Relay::start(url).ok()).flatten();
        let url = relay.as_ref().map_or(url.to_string(), Relay::url);
        // The relay stays silent through outages, so mpv must wait for it (0 = no
        // timeout; values above about 2000 are rejected and nothing plays).
        let network_timeout = if relay.is_some() { 0 } else { 20 };
        let mut cmd = Command::new(find_mpv());
        cmd.arg(format!("--wid={}", self.host as isize))
            .arg("--no-terminal")
            .arg("--force-window=immediate")
            .arg("--idle=no")
            .arg("--keep-open=no")
            .arg("--osc=no")
            .arg("--input-cursor=no")
            .arg("--input-vo-keyboard=no")
            .arg("--hwdec=auto-safe")
            // Classic (blit) presentation: a flip-model swap chain in a child
            // window can be put on a hardware overlay, which makes the mouse
            // and window dragging stutter on some GPUs (NVIDIA especially).
            .arg("--d3d11-flip=no")
            .arg("--cache=yes")
            .arg(format!("--network-timeout={network_timeout}"))
            .arg(format!("--volume={}", volume.round()))
            .arg(format!("--mute={}", if muted { "yes" } else { "no" }))
            .arg(format!("--sub-visibility={}", if captions { "yes" } else { "no" }))
            .arg(format!("--input-ipc-server={}", self.ipc_path))
            .arg(format!("--force-media-title={title}"));
        // mpv's log file is always at debug level (tens of thousands of lines
        // an hour), so it's only written when asked for.
        if std::env::var_os("UNITV_MPV_LOG").is_some() {
            cmd.arg(format!("--log-file={}", std::env::temp_dir().join("unitv-mpv.log").display()));
        }
        if vod && start_secs > 1.0 {
            cmd.arg(format!("--start={start_secs:.0}"));
        }
        if let Some((script, shader)) = picture_files() {
            cmd.arg(format!("--script={}", script.display()))
                .arg(format!(
                    "--script-opts=unitv-vsr={},unitv-hdr={},unitv-deint={},unitv-target={target_height}",
                    yes(picture.ai_upscale),
                    yes(picture.rtx_hdr),
                    yes(picture.deinterlace)
                ))
                .arg(format!("--glsl-shaders={}", shader.display()));
        }
        for (name, value) in picture_props(&picture) {
            cmd.arg(format!("--{name}={value}"));
        }
        let timeshift_secs = if vod { 0.0 } else { timeshift_minutes as f64 * 60.0 };
        if timeshift_secs > 0.0 {
            std::fs::create_dir_all(&self.cache_dir)
                .map_err(|e| format!("Could not create the timeshift folder: {e}"))?;
            cmd.arg("--cache-on-disk=yes")
                .arg(format!("--demuxer-cache-dir={}", self.cache_dir.display()))
                .arg("--demuxer-seekable-cache=yes")
                // Otherwise the back buffer borrows unused forward space and
                // the limit below never trims anything.
                .arg("--demuxer-donate-buffer=no")
                .arg(format!("--demuxer-max-back-bytes={INITIAL_INDEX_BYTES}"))
                .arg(format!("--demuxer-max-bytes={INITIAL_INDEX_BYTES}"));
        }
        cmd.arg("--")
            .arg(&url)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW);
        match cmd.spawn() {
            Ok(child) => {
                self.job.add(&child);
                self.child = Some(child);
                self.relay = relay;
                self.timeshift_secs = timeshift_secs;
                self.vod = vod;
                if timeshift_secs > 0.0 || vod {
                    self.monitor_stop = Arc::new(AtomicBool::new(false));
                    let (path, url, timeline, stop) = (
                        self.ipc_path.clone(),
                        url,
                        self.timeline.clone(),
                        self.monitor_stop.clone(),
                    );
                    std::thread::spawn(move || {
                        if vod {
                            monitor_vod(&path, &timeline, &stop)
                        } else {
                            monitor(&path, &url, &timeline, &stop, timeshift_secs)
                        }
                    });
                }
                Ok(())
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Err(
                "mpv.exe not found. Put mpv.exe next to unitv.exe (or in an 'mpv' folder \
                 beside it), or add it to PATH. Get it from https://mpv.io/installation/"
                    .into(),
            ),
            Err(e) => Err(format!("Could not start mpv: {e}")),
        }
    }

    pub fn stop(&mut self) {
        self.monitor_stop.store(true, Ordering::Relaxed);
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        self.relay = None;
        *self.timeline.lock().unwrap() = None;
        self.timeshift_secs = 0.0;
        self.vod = false;
        self.delete_cache();
        self.hide();
    }

    /// Remove the buffered video of this run from disk.
    fn delete_cache(&self) {
        if self.cache_dir.exists() {
            let _ = std::fs::remove_dir_all(&self.cache_dir);
        }
    }

    /// Reports how mpv exited, if it exited on its own.
    pub fn poll(&mut self) -> Option<Exit> {
        let status = self.child.as_mut()?.try_wait().ok()??;
        self.child = None;
        self.stop();
        let code = status.code();
        Some(Exit {
            message: match code {
                Some(0) => "Stream ended.".into(),
                Some(2) => "Could not play this stream (offline, wrong ID, or try switching \
                            TS/M3U8 in Settings)."
                    .into(),
                code => format!("Player stopped (exit code {code:?})."),
            },
            never_opened: code == Some(2),
            ended: code == Some(0),
        })
    }

    /// Moves and sizes the video window. While the size keeps changing (the
    /// app window being resized), mpv rebuilds its swap chain on every size,
    /// so sizes are applied at most every RESIZE_GAP; returns true when a
    /// size is still waiting, and the caller should repaint again soon.
    pub fn set_bounds(&mut self, rect: Rect, pixels_per_point: f32) -> bool {
        let b = [
            (rect.min.x * pixels_per_point).round() as i32,
            (rect.min.y * pixels_per_point).round() as i32,
            (rect.width() * pixels_per_point).round().max(1.0) as i32,
            (rect.height() * pixels_per_point).round().max(1.0) as i32,
        ];
        let resized = self.bounds.is_some_and(|old| old[2..] != b[2..]);
        if resized && self.visible && self.last_resize.is_some_and(|t| t.elapsed() < RESIZE_GAP) {
            return true;
        }
        if self.bounds != Some(b) || !self.visible {
            if resized {
                self.last_resize = Some(Instant::now());
            }
            // SAFETY: `host` is a window we created and still own.
            unsafe {
                SetWindowPos(
                    self.host,
                    std::ptr::null_mut(),
                    b[0],
                    b[1],
                    b[2],
                    b[3],
                    SWP_NOACTIVATE | SWP_NOZORDER | SWP_SHOWWINDOW,
                );
            }
            self.bounds = Some(b);
            self.visible = true;
        }
        false
    }

    /// Cut holes into the video window so egui widgets drawn at `holes` (in
    /// points, like `video`) show on top of the video, and round its corners
    /// by `radius` points: only the top ones, or all with `round_bottom`.
    /// No holes and no radius = plain window.
    pub fn set_cutouts(&mut self, video: Rect, holes: &[Rect], radius: f32, round_bottom: bool, pixels_per_point: f32) {
        let Some([_, _, w, h]) = self.bounds else { return };
        let radius = (radius * pixels_per_point).round() as i32;
        let rects: Vec<[i32; 4]> = holes
            .iter()
            .map(|r| {
                let r = r.translate(-video.min.to_vec2());
                [
                    (r.min.x * pixels_per_point).floor() as i32,
                    (r.min.y * pixels_per_point).floor() as i32,
                    (r.max.x * pixels_per_point).ceil() as i32,
                    (r.max.y * pixels_per_point).ceil() as i32,
                ]
            })
            .collect();
        let wanted = (!rects.is_empty() || radius > 0).then_some((w, h, radius, round_bottom, rects));
        if wanted == self.cutouts {
            return;
        }
        // SAFETY: `host` is a window we created; the system owns the region
        // once SetWindowRgn succeeds, the temporary hole regions are freed.
        unsafe {
            match &wanted {
                None => {
                    SetWindowRgn(self.host, std::ptr::null_mut(), 1);
                }
                Some((w, h, radius, round_bottom, rects)) => {
                    let region = if *radius > 0 {
                        let d = radius * 2;
                        // Otherwise it runs past the bottom edge so only the top corners are round.
                        let bottom = if *round_bottom { h + 1 } else { h + d };
                        CreateRoundRectRgn(0, 0, w + 1, bottom, d, d)
                    } else {
                        CreateRectRgn(0, 0, *w, *h)
                    };
                    for r in rects {
                        let hole = CreateRectRgn(r[0], r[1], r[2], r[3]);
                        CombineRgn(region, region, hole, RGN_DIFF);
                        DeleteObject(hole);
                    }
                    if SetWindowRgn(self.host, region, 1) == 0 {
                        DeleteObject(region);
                    }
                }
            }
        }
        self.cutouts = wanted;
    }

    pub fn hide(&mut self) {
        if self.visible {
            // SAFETY: `host` is a window we created and still own.
            unsafe { ShowWindow(self.host, SW_HIDE) };
            self.visible = false;
        }
    }

    /// Applies picture settings to what's playing: only those that differ
    /// from `old` (all of them without it).
    pub fn set_picture(&self, old: Option<&Picture>, p: &Picture, target_height: u32) {
        let before = old.map(picture_props).unwrap_or_default();
        for (name, value) in picture_props(p) {
            if before.iter().any(|(n, v)| *n == name && *v == value) {
                continue;
            }
            let value = serde_json::to_string(&value).unwrap_or_default();
            self.send(&format!(r#"{{"command":["set_property","{name}",{value}]}}"#));
        }
        if old.is_some_and(|o| (o.ai_upscale, o.rtx_hdr, o.deinterlace) == (p.ai_upscale, p.rtx_hdr, p.deinterlace)) {
            return;
        }
        self.send(&format!(
            r#"{{"command":["script-message","unitv-picture","{}","{}","{}","{target_height}"]}}"#,
            yes(p.ai_upscale),
            yes(p.rtx_hdr),
            yes(p.deinterlace)
        ));
    }

    pub fn set_volume(&self, volume: f32) {
        self.send(&format!(
            r#"{{"command":["set_property","volume",{}]}}"#,
            volume.round()
        ));
    }

    /// Shows or hides the stream's captions (subtitles).
    pub fn set_captions(&self, on: bool) {
        self.send(&format!(r#"{{"command":["set_property","sub-visibility",{on}]}}"#));
    }

    pub fn set_muted(&self, muted: bool) {
        self.send(&format!(r#"{{"command":["set_property","mute",{muted}]}}"#));
    }

    pub fn set_paused(&self, paused: bool) {
        self.send(&format!(r#"{{"command":["set_property","pause",{paused}]}}"#));
        if let Some(tl) = self.timeline.lock().unwrap().as_mut() {
            tl.paused = paused;
        }
    }

    /// Jump to an absolute stream timestamp (inside the timeshift buffer, or
    /// seconds into a movie).
    pub fn seek_to(&self, t: f64) {
        self.send(&format!(r#"{{"command":["seek",{t:.3},"absolute"]}}"#));
        // Show the new position right away instead of waiting for the monitor.
        if let Some(tl) = self.timeline.lock().unwrap().as_mut() {
            tl.pos = t;
        }
    }

    fn send(&self, json: &str) {
        if self.child.is_none() {
            return;
        }
        if let Ok(mut pipe) = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(&self.ipc_path)
        {
            let _ = pipe.write_all(json.as_bytes());
            let _ = pipe.write_all(b"\n");
            let _ = pipe.flush();
        }
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        self.stop();
        // Only succeeds once empty, so another running copy's cache is left alone.
        let _ = std::fs::remove_dir(cache_root());
        // SAFETY: `host` is a window we created and still own.
        unsafe { DestroyWindow(self.host) };
    }
}

/// Background thread: polls mpv over IPC for the playback position and the
/// buffered range, keeps about `window_secs` seekable, and bounds disk use.
fn monitor(
    path: &str,
    url: &str,
    timeline: &Mutex<Option<Timeline>>,
    stop: &AtomicBool,
    window_secs: f64,
) {
    let Some(pipe) = connect(path, stop) else { return };
    let mut ipc = Ipc { reader: BufReader::new(&pipe), writer: &pipe, next_id: 1 };
    if ipc.request(r#""disable_event","all""#).is_err() {
        return;
    }
    let mut index_limit = INITIAL_INDEX_BYTES as f64;
    let mut last_resize = Instant::now();
    // Earliest timestamp recorded into the current cache file.
    let mut recorded_from: Option<f64> = None;
    while !stop.load(Ordering::Relaxed) {
        let (Ok(pos), Ok(cache), Ok(paused)) = (
            ipc.request(r#""get_property","time-pos""#),
            ipc.request(r#""get_property","demuxer-cache-state""#),
            ipc.request(r#""get_property","pause""#),
        ) else {
            break;
        };
        let ranges: Vec<(f64, f64)> = cache
            .as_ref()
            .and_then(|c| c.get("seekable-ranges"))
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(|r| Some((r.get("start")?.as_f64()?, r.get("end")?.as_f64()?)))
                    .collect()
            })
            .unwrap_or_default();
        // The buffer can split into several ranges; use the one holding live.
        let live = ranges.iter().copied().max_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((start, _)) = live {
            recorded_from = Some(recorded_from.map_or(start, |r: f64| r.min(start)));
        }
        let state = match (pos.and_then(|v| v.as_f64()), live) {
            (Some(pos), Some((start, end))) => Some(Timeline {
                pos,
                start: start.min(pos),
                end: end.max(pos),
                paused: paused.and_then(|v| v.as_bool()).unwrap_or(false),
            }),
            _ => None,
        };
        if stop.load(Ordering::Relaxed) {
            break;
        }
        *timeline.lock().unwrap() = state;

        // Size the index so it covers the timeshift window.
        let buffered: f64 = ranges.iter().map(|r| r.1 - r.0).sum();
        let total = cache.as_ref().and_then(|c| c.get("total-bytes")).and_then(Value::as_f64);
        if let Some(total) = total {
            if buffered > 60.0 && last_resize.elapsed() > Duration::from_secs(30) {
                last_resize = Instant::now();
                let wanted =
                    (total / buffered * window_secs * 1.15).clamp(MIN_INDEX_BYTES, MAX_INDEX_BYTES);
                if (wanted - index_limit).abs() > index_limit * 0.2 {
                    index_limit = wanted;
                    let cmd = format!(r#""set_property","demuxer-max-back-bytes","{}""#, wanted as u64);
                    if ipc.request(&cmd).is_err() {
                        return;
                    }
                }
            }
        }

        // Start a fresh cache file once too much has been recorded, but only
        // when the viewer is at live so nothing they're watching is lost.
        if let (Some(tl), Some(from)) = (state, recorded_from) {
            let at_live = tl.end - tl.pos < 5.0 && !tl.paused;
            if at_live && tl.end - from > window_secs * MAX_RECORDED_WINDOWS {
                let url = serde_json::to_string(url).unwrap_or_default();
                if ipc.request(&format!(r#""loadfile",{url},"replace""#)).is_err() {
                    return;
                }
                recorded_from = None;
                index_limit = INITIAL_INDEX_BYTES as f64;
                let cmd = format!(r#""set_property","demuxer-max-back-bytes","{INITIAL_INDEX_BYTES}""#);
                if ipc.request(&cmd).is_err() {
                    return;
                }
            }
        }
        std::thread::sleep(Duration::from_millis(250));
    }
}

/// Opens mpv's IPC pipe, waiting for mpv to create it.
fn connect(path: &str, stop: &AtomicBool) -> Option<std::fs::File> {
    let started = Instant::now();
    loop {
        if stop.load(Ordering::Relaxed) || started.elapsed() > Duration::from_secs(30) {
            return None;
        }
        match std::fs::OpenOptions::new().read(true).write(true).open(path) {
            Ok(f) => return Some(f),
            Err(_) => std::thread::sleep(Duration::from_millis(200)),
        }
    }
}

/// Background thread for movies: polls the position and the duration.
fn monitor_vod(path: &str, timeline: &Mutex<Option<Timeline>>, stop: &AtomicBool) {
    let Some(pipe) = connect(path, stop) else { return };
    let mut ipc = Ipc { reader: BufReader::new(&pipe), writer: &pipe, next_id: 1 };
    if ipc.request(r#""disable_event","all""#).is_err() {
        return;
    }
    while !stop.load(Ordering::Relaxed) {
        let (Ok(pos), Ok(duration), Ok(paused)) = (
            ipc.request(r#""get_property","time-pos""#),
            ipc.request(r#""get_property","duration""#),
            ipc.request(r#""get_property","pause""#),
        ) else {
            break;
        };
        let state = match (pos.and_then(|v| v.as_f64()), duration.and_then(|v| v.as_f64())) {
            (Some(pos), Some(end)) if end > 0.0 => Some(Timeline {
                pos: pos.clamp(0.0, end),
                start: 0.0,
                end,
                paused: paused.and_then(|v| v.as_bool()).unwrap_or(false),
            }),
            _ => None,
        };
        if stop.load(Ordering::Relaxed) {
            break;
        }
        *timeline.lock().unwrap() = state;
        std::thread::sleep(Duration::from_millis(250));
    }
}

/// Request/response connection to mpv's JSON IPC.
struct Ipc<'a> {
    reader: BufReader<&'a std::fs::File>,
    writer: &'a std::fs::File,
    next_id: u64,
}

impl Ipc<'_> {
    /// Sends a command (its JSON array items, without brackets) and returns the
    /// reply's `data`, or None if mpv reported an error such as "property
    /// unavailable". Err means the pipe is gone.
    fn request(&mut self, args: &str) -> Result<Option<Value>, ()> {
        let id = self.next_id;
        self.next_id += 1;
        let msg = format!(r#"{{"command":[{args}],"request_id":{id}}}"#) + "\n";
        self.writer.write_all(msg.as_bytes()).map_err(|_| ())?;
        let mut line = String::new();
        loop {
            line.clear();
            if self.reader.read_line(&mut line).map_err(|_| ())? == 0 {
                return Err(());
            }
            let Ok(reply) = serde_json::from_str::<Value>(&line) else { continue };
            if reply.get("request_id").and_then(Value::as_u64) != Some(id) {
                continue;
            }
            if reply.get("error").and_then(Value::as_str) != Some("success") {
                return Ok(None);
            }
            return Ok(reply.get("data").cloned());
        }
    }
}

fn find_mpv() -> PathBuf {
    let mut candidates = Vec::new();
    if let Some(dir) = std::env::current_exe().ok().and_then(|p| p.parent().map(PathBuf::from)) {
        candidates.push(dir.join("mpv.exe"));
        candidates.push(dir.join("mpv").join("mpv.exe"));
    }
    if let Some(home) = std::env::var_os("USERPROFILE").map(PathBuf::from) {
        candidates.push(home.join(r"scoop\apps\mpv\current\mpv.exe"));
    }
    for program_files in ["ProgramFiles", "ProgramFiles(x86)"] {
        if let Some(dir) = std::env::var_os(program_files).map(PathBuf::from) {
            candidates.push(dir.join(r"MPV Player\mpv.exe"));
            candidates.push(dir.join(r"mpv\mpv.exe"));
        }
    }
    if let Some(local) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) {
        candidates.push(local.join(r"Programs\mpv\mpv.exe"));
    }
    candidates
        .into_iter()
        .find(|p| p.is_file())
        .unwrap_or_else(|| PathBuf::from("mpv"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Needs mpv installed: `cargo test -- --ignored`.
    #[test]
    #[ignore]
    fn vod_monitor_reads_position_and_length() {
        let pipe = format!(r"\\.\pipe\unitv-test-{}", std::process::id());
        // A 60 second file, like a movie (a generated stream has no known length).
        let file = std::env::temp_dir().join("unitv-test-60s.mkv");
        if !file.is_file() {
            let status = Command::new(find_mpv())
                .args(["--no-terminal", "--ovc=mpeg4", "--of=matroska"])
                .arg(format!("--o={}", file.display()))
                .arg("av://lavfi:testsrc=duration=60:size=160x120:rate=10")
                .status()
                .expect("mpv");
            assert!(status.success() && file.is_file(), "could not make the test file");
        }
        let mut child = Command::new(find_mpv())
            .args(["--no-terminal", "--vo=null", "--ao=null", "--idle=no", "--start=20"])
            .arg(format!("--input-ipc-server={pipe}"))
            .arg(&file)
            .spawn()
            .expect("mpv");
        let timeline = Arc::new(Mutex::new(None));
        let stop = Arc::new(AtomicBool::new(false));
        let (p, t, s) = (pipe.clone(), timeline.clone(), stop.clone());
        let worker = std::thread::spawn(move || monitor_vod(&p, &t, &s));
        let started = Instant::now();
        let tl = loop {
            if let Some(tl) = *timeline.lock().unwrap() {
                break tl;
            }
            assert!(started.elapsed() < Duration::from_secs(15), "no position from mpv");
            std::thread::sleep(Duration::from_millis(100));
        };
        assert!((tl.end - 60.0).abs() < 1.0, "length {}", tl.end);
        assert!(tl.pos >= 19.0, "started at {}", tl.pos);
        stop.store(true, Ordering::Relaxed);
        worker.join().unwrap();
        let _ = child.kill();
    }

    #[test]
    fn closing_the_job_kills_its_processes() {
        let job = KillOnExit::new();
        let mut child = Command::new("ping")
            .args(["-n", "30", "127.0.0.1"])
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        job.add(&child);
        assert!(child.try_wait().unwrap().is_none());
        let closed = Instant::now();
        drop(job);
        while child.try_wait().unwrap().is_none() {
            assert!(closed.elapsed() < Duration::from_secs(3), "still running");
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}
