//! Keeps the main window on screen when it moves to a monitor with a
//! different scale factor (e.g. a TV set to 300%), where Windows would
//! otherwise grow it past the edges of the screen.

use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use crate::config::PipPlace;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromRect, MonitorFromWindow, HMONITOR, MONITORINFO, MONITORINFOEXW,
    MONITOR_DEFAULTTONEAREST,
};
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallWindowProcW, GetCursorPos, GetWindowPlacement, GetWindowRect, IsZoomed, SetWindowLongPtrW,
    SetWindowPlacement, SetWindowPos, ShowWindow, GWLP_WNDPROC, SWP_NOACTIVATE, SWP_NOSIZE,
    HTBOTTOM, HTBOTTOMLEFT, HTBOTTOMRIGHT, HTLEFT, HTRIGHT, HTTOP, HTTOPLEFT, HTTOPRIGHT,
    SWP_NOZORDER, SW_RESTORE, WINDOWPLACEMENT, WM_DPICHANGED, WM_NCHITTEST, WNDPROC,
};

/// Fraction of the monitor work area the window may use after a fit.
const MAX_FRACTION: f32 = 0.92;
/// Physical pixels a window may exceed the work area by before it counts as oversized.
const SLACK: i32 = 32;

/// winit's window procedure, which ours wraps.
static PREV_WNDPROC: AtomicIsize = AtomicIsize::new(0);
/// Whether the borderless window can be resized by dragging its edges.
static EDGE_RESIZE: AtomicBool = AtomicBool::new(false);
/// Width of that resize border, in physical pixels at 96 DPI.
const EDGE_PX: i32 = 8;

/// Let the (borderless) window be resized from its edges and corners.
pub fn set_edge_resize(on: bool) {
    EDGE_RESIZE.store(on, Ordering::SeqCst);
}

/// DPI the window currently has.
static WINDOW_DPI: AtomicU32 = AtomicU32::new(96);

pub struct WindowFit {
    hwnd: HWND,
    last_scale: Option<f32>,
    pending: bool,
}

impl WindowFit {
    pub fn attach(frame: &eframe::Frame) -> Option<Self> {
        let handle = frame.window_handle().ok()?;
        let RawWindowHandle::Win32(h) = handle.as_raw() else { return None };
        let hwnd = h.hwnd.get() as HWND;
        // SAFETY: wrapping the window procedure of our own top-level window;
        // `wndproc` forwards every message to the previous procedure.
        unsafe {
            WINDOW_DPI.store(GetDpiForWindow(hwnd).max(96), Ordering::SeqCst);
            let proc: unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT = wndproc;
            let prev = SetWindowLongPtrW(hwnd, GWLP_WNDPROC, proc as isize);
            PREV_WNDPROC.store(prev, Ordering::SeqCst);
        }
        Some(Self { hwnd, last_scale: None, pending: false })
    }

    /// Call once per frame with the current native scale factor.
    pub fn update(&mut self, scale: Option<f32>, fullscreen: bool) {
        if let Some(scale) = scale {
            if self.last_scale.is_some_and(|prev| (prev - scale).abs() > 0.01) {
                self.pending = true;
            }
            self.last_scale = Some(scale);
        }
        if fullscreen || left_button_down() {
            // Wait until the user lets go of the title bar, otherwise moving
            // the window would fight the drag.
            return;
        }
        // After a scale change, pull the window fully onto its monitor. At any
        // other time only fix a window that is bigger than its monitor, so a
        // window the user parked partly off screen is left alone.
        let only_oversized = !self.pending;
        self.pending = false;
        // SAFETY: plain Win32 calls on our own top-level window handle.
        unsafe {
            let monitor = MonitorFromWindow(self.hwnd, MONITOR_DEFAULTTONEAREST);
            fit(self.hwnd, monitor, only_oversized);
        }
    }
}

impl WindowFit {
    /// Current position/size/maximized state, to come back to later.
    pub fn placement(&self) -> Option<WINDOWPLACEMENT> {
        // SAFETY: plain Win32 calls on our own top-level window handle.
        unsafe {
            let mut wp: WINDOWPLACEMENT = std::mem::zeroed();
            wp.length = std::mem::size_of::<WINDOWPLACEMENT>() as u32;
            (GetWindowPlacement(self.hwnd, &mut wp) != 0).then_some(wp)
        }
    }

    pub fn restore_placement(&self, wp: &WINDOWPLACEMENT) {
        // SAFETY: plain Win32 call on our own top-level window handle.
        unsafe { SetWindowPlacement(self.hwnd, wp) };
    }

    /// Whether the mouse cursor is over the window, asked from Windows
    /// directly (egui can be told the mouse left when the video's cut-outs
    /// change under a still cursor).
    pub fn cursor_inside(&self) -> bool {
        // SAFETY: plain Win32 queries.
        unsafe {
            let mut pt = std::mem::zeroed();
            let mut r: RECT = std::mem::zeroed();
            GetCursorPos(&mut pt) != 0
                && GetWindowRect(self.hwnd, &mut r) != 0
                && pt.x >= r.left
                && pt.x < r.right
                && pt.y >= r.top
                && pt.y < r.bottom
        }
    }

    /// The window's current rect and the screen it is on.
    pub fn place(&self) -> Option<PipPlace> {
        // SAFETY: plain Win32 calls on our own top-level window handle.
        unsafe {
            let mut r: RECT = std::mem::zeroed();
            if GetWindowRect(self.hwnd, &mut r) == 0 {
                return None;
            }
            let monitor = monitor_name(MonitorFromWindow(self.hwnd, MONITOR_DEFAULTTONEAREST))?;
            Some(PipPlace { monitor, x: r.left, y: r.top, w: r.right - r.left, h: r.bottom - r.top })
        }
    }

    /// Un-maximize and move the window to `saved` if that was on the screen
    /// the window is on now; otherwise make it `w` x `h` physical pixels in
    /// the top-left corner of this screen.
    pub fn place_on_screen(&self, saved: Option<&PipPlace>, w: i32, h: i32, margin: i32) {
        // SAFETY: plain Win32 calls on our own top-level window handle.
        unsafe {
            if IsZoomed(self.hwnd) != 0 {
                ShowWindow(self.hwnd, SW_RESTORE);
            }
            let monitor = MonitorFromWindow(self.hwnd, MONITOR_DEFAULTTONEAREST);
            let Some((work, _)) = monitor_rects(monitor) else { return };
            let name = monitor_name(monitor);
            let (x, y, w, h) = match saved.filter(|p| Some(&p.monitor) == name.as_ref()) {
                Some(p) => {
                    // Keep it on screen in case the screen's layout changed.
                    let w = p.w.min(work.right - work.left);
                    let h = p.h.min(work.bottom - work.top);
                    (p.x.clamp(work.left, work.right - w), p.y.clamp(work.top, work.bottom - h), w, h)
                }
                None => (work.left + margin, work.top + margin, w, h),
            };
            SetWindowPos(self.hwnd, std::ptr::null_mut(), x, y, w, h, SWP_NOZORDER | SWP_NOACTIVATE);
        }
    }
}

fn left_button_down() -> bool {
    // SAFETY: plain Win32 query.
    unsafe { GetAsyncKeyState(VK_LBUTTON as i32) as u16 & 0x8000 != 0 }
}

/// For a DPI change made without dragging (e.g. Win+Shift+Arrow), steers
/// winit's handling so the window lands inside the monitor Windows moved it
/// to. winit resizes the window itself, keeping the top-left corner Windows
/// suggests; on a screen with a bigger scale the grown window can then hang
/// mostly over the old monitor, which makes Windows switch the DPI straight
/// back and the window bounce between screens instead of moving.
unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    // SAFETY: PREV_WNDPROC holds the procedure returned by SetWindowLongPtrW.
    let prev: WNDPROC = std::mem::transmute(PREV_WNDPROC.load(Ordering::SeqCst));
    if msg == WM_NCHITTEST && EDGE_RESIZE.load(Ordering::SeqCst) {
        if let Some(hit) = edge_hit(hwnd, lparam) {
            return hit as LRESULT;
        }
    }
    if msg != WM_DPICHANGED {
        return CallWindowProcW(prev, hwnd, msg, wparam, lparam);
    }
    let new_dpi = (wparam & 0xffff) as u32;
    let old_dpi = WINDOW_DPI.swap(new_dpi, Ordering::SeqCst);
    // lparam points to the rect Windows suggests on the new monitor.
    let suggested = *(lparam as *const RECT);
    let monitor = MonitorFromRect(&suggested, MONITOR_DEFAULTTONEAREST);
    let mut cur: RECT = std::mem::zeroed();
    let (Some((work, full)), true) = (monitor_rects(monitor), GetWindowRect(hwnd, &mut cur) != 0)
    else {
        return CallWindowProcW(prev, hwnd, msg, wparam, lparam);
    };
    let fullscreen = cur.left == full.left
        && cur.top == full.top
        && cur.right == full.right
        && cur.bottom == full.bottom;
    if IsZoomed(hwnd) != 0 || fullscreen || old_dpi == 0 {
        return CallWindowProcW(prev, hwnd, msg, wparam, lparam);
    }
    if left_button_down() {
        // Dragging: Windows switches the DPI once the suggested rect is mostly
        // on the new monitor, while the old-size window is still mostly on the
        // old one. winit then "nudges" its resized window back toward the old
        // monitor, the DPI flips back and forth and the size compounds. Briefly
        // parking the window on the new monitor makes winit accept Windows'
        // suggested rect as is.
        let (w, h) = (cur.right - cur.left, cur.bottom - cur.top);
        let left = suggested.left.clamp(full.left, (full.right - w).max(full.left));
        let top = suggested.top.clamp(full.top, (full.bottom - h).max(full.top));
        SetWindowPos(
            hwnd,
            std::ptr::null_mut(),
            left,
            top,
            0,
            0,
            SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
        );
        return CallWindowProcW(prev, hwnd, msg, wparam, lparam);
    }

    // Size winit will give the window: same logical size at the new DPI.
    let ratio = new_dpi as f32 / old_dpi as f32;
    let w = ((cur.right - cur.left) as f32 * ratio) as i32;
    let h = ((cur.bottom - cur.top) as f32 * ratio) as i32;
    let (work_w, work_h) = (work.right - work.left, work.bottom - work.top);
    // Pick a top-left that keeps it (as far as it fits) inside the work area.
    let left = suggested.left.clamp(work.left, (work.right - w).max(work.left));
    let top = suggested.top.clamp(work.top, (work.bottom - h).max(work.top));
    let mut steered = RECT {
        left,
        top,
        right: left + (suggested.right - suggested.left),
        bottom: top + (suggested.bottom - suggested.top),
    };
    // With Win+Shift+Arrow, Windows sends this before moving the window, and
    // winit nudges the window back toward whichever monitor it is on now.
    // So put it on the target monitor first.
    SetWindowPos(
        hwnd,
        std::ptr::null_mut(),
        left,
        top,
        0,
        0,
        SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
    );
    let result = CallWindowProcW(prev, hwnd, msg, wparam, &mut steered as *mut RECT as LPARAM);

    // Still bigger than the screen (e.g. a TV at 300%): shrink it in place.
    if w > work_w + SLACK || h > work_h + SLACK {
        fit(hwnd, monitor, true);
    }
    result
}

/// Which resize edge/corner (if any) the screen point in `lparam` is on.
unsafe fn edge_hit(hwnd: HWND, lparam: LPARAM) -> Option<u32> {
    let (x, y) = ((lparam & 0xffff) as i16 as i32, ((lparam >> 16) & 0xffff) as i16 as i32);
    let mut r: RECT = std::mem::zeroed();
    if GetWindowRect(hwnd, &mut r) == 0 {
        return None;
    }
    let edge = EDGE_PX * WINDOW_DPI.load(Ordering::SeqCst) as i32 / 96;
    let (left, right) = (x < r.left + edge, x >= r.right - edge);
    let (top, bottom) = (y < r.top + edge, y >= r.bottom - edge);
    Some(match (left, right, top, bottom) {
        (true, _, true, _) => HTTOPLEFT,
        (_, true, true, _) => HTTOPRIGHT,
        (true, _, _, true) => HTBOTTOMLEFT,
        (_, true, _, true) => HTBOTTOMRIGHT,
        (true, ..) => HTLEFT,
        (_, true, ..) => HTRIGHT,
        (_, _, true, _) => HTTOP,
        (_, _, _, true) => HTBOTTOM,
        _ => return None,
    })
}

/// Windows' device name of a monitor, e.g. `\\.\DISPLAY1`.
unsafe fn monitor_name(monitor: HMONITOR) -> Option<String> {
    let mut info: MONITORINFOEXW = std::mem::zeroed();
    info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
    if GetMonitorInfoW(monitor, &mut info as *mut MONITORINFOEXW as *mut MONITORINFO) == 0 {
        return None;
    }
    let len = info.szDevice.iter().position(|&c| c == 0).unwrap_or(info.szDevice.len());
    Some(String::from_utf16_lossy(&info.szDevice[..len]))
}

/// Work area and full rect of a monitor.
unsafe fn monitor_rects(monitor: HMONITOR) -> Option<(RECT, RECT)> {
    let mut info: MONITORINFO = std::mem::zeroed();
    info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
    (GetMonitorInfoW(monitor, &mut info) != 0).then_some((info.rcWork, info.rcMonitor))
}

/// Shrink and move the window so it lies inside `monitor`'s work area.
unsafe fn fit(hwnd: HWND, monitor: HMONITOR, only_oversized: bool) {
    if IsZoomed(hwnd) != 0 {
        return;
    }
    let Some((work, m)) = monitor_rects(monitor) else { return };
    let mut win: RECT = std::mem::zeroed();
    if GetWindowRect(hwnd, &mut win) == 0 {
        return;
    }
    if win.left == m.left && win.top == m.top && win.right == m.right && win.bottom == m.bottom {
        return; // fullscreen
    }
    let (work_w, work_h) = (work.right - work.left, work.bottom - work.top);
    let (win_w, win_h) = (win.right - win.left, win.bottom - win.top);

    // Slack for the invisible resize borders Windows counts in the rect.
    let oversized = win_w > work_w + SLACK || win_h > work_h + SLACK;
    if only_oversized && !oversized {
        return;
    }
    let fits = win_w <= work_w
        && win_h <= work_h
        && win.left >= work.left
        && win.top >= work.top
        && win.right <= work.right
        && win.bottom <= work.bottom;
    if fits {
        return;
    }

    let max_w = (work_w as f32 * MAX_FRACTION) as i32;
    let max_h = (work_h as f32 * MAX_FRACTION) as i32;
    let w = win_w.min(max_w);
    let h = win_h.min(max_h);
    // Keep the window where it is if possible, otherwise center it.
    let x = if win_w > max_w {
        work.left + (work_w - w) / 2
    } else {
        win.left.clamp(work.left, work.right - w)
    };
    let y = if win_h > max_h {
        work.top + (work_h - h) / 2
    } else {
        win.top.clamp(work.top, work.bottom - h)
    };
    SetWindowPos(hwnd, std::ptr::null_mut(), x, y, w, h, SWP_NOZORDER | SWP_NOACTIVATE);
}
