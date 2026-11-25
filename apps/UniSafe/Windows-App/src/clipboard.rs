//! Files on the Windows clipboard (copied or cut in Explorer), and putting
//! files from the safe's drive on it.

use std::path::PathBuf;
use windows_sys::Win32::Foundation::HANDLE;
use windows_sys::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard, RegisterClipboardFormatW,
    SetClipboardData,
};
use windows_sys::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
use windows_sys::Win32::System::Ole::CF_HDROP;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_CONTROL, VK_V};
use windows_sys::Win32::UI::Shell::{DragQueryFileW, DROPFILES, HDROP};

const DROPEFFECT_MOVE: u32 = 2;

/// Ctrl+V is held down right now. The window library only reports Ctrl+V
/// when the clipboard holds text, never for copied files, so the keyboard
/// is asked directly.
pub fn ctrl_v_down() -> bool {
    // SAFETY: plain reads of the keyboard state.
    unsafe { GetAsyncKeyState(VK_CONTROL as i32) < 0 && GetAsyncKeyState(VK_V as i32) < 0 }
}

fn preferred_effect_format() -> u32 {
    let name: Vec<u16> = "Preferred DropEffect".encode_utf16().chain(std::iter::once(0)).collect();
    unsafe { RegisterClipboardFormatW(name.as_ptr()) }
}

/// Files on the clipboard, and whether they were cut (to be moved).
pub fn files() -> Option<(Vec<PathBuf>, bool)> {
    unsafe {
        if IsClipboardFormatAvailable(CF_HDROP as u32) == 0 || OpenClipboard(std::ptr::null_mut()) == 0 {
            return None;
        }
        let mut out = Vec::new();
        let drop = GetClipboardData(CF_HDROP as u32) as HDROP;
        if !drop.is_null() {
            let count = DragQueryFileW(drop, u32::MAX, std::ptr::null_mut(), 0);
            for i in 0..count {
                let len = DragQueryFileW(drop, i, std::ptr::null_mut(), 0) as usize;
                let mut buf = vec![0u16; len + 1];
                DragQueryFileW(drop, i, buf.as_mut_ptr(), buf.len() as u32);
                out.push(PathBuf::from(String::from_utf16_lossy(&buf[..len])));
            }
        }
        let mut cut = false;
        let effect = GetClipboardData(preferred_effect_format());
        if !effect.is_null() {
            let p = GlobalLock(effect) as *const u32;
            if !p.is_null() {
                cut = *p & DROPEFFECT_MOVE != 0;
                GlobalUnlock(effect);
            }
        }
        CloseClipboard();
        (!out.is_empty()).then_some((out, cut))
    }
}

/// Puts `paths` on the clipboard as files, copied or cut, for pasting in Explorer.
pub fn set_files(paths: &[PathBuf], cut: bool) -> bool {
    let mut list: Vec<u16> = Vec::new();
    for p in paths {
        list.extend(p.as_os_str().to_string_lossy().encode_utf16());
        list.push(0);
    }
    list.push(0);
    let header = std::mem::size_of::<DROPFILES>();
    let bytes = header + list.len() * 2;
    unsafe {
        if OpenClipboard(std::ptr::null_mut()) == 0 {
            return false;
        }
        EmptyClipboard();
        let mem = GlobalAlloc(GMEM_MOVEABLE, bytes);
        let p = GlobalLock(mem) as *mut u8;
        let df = DROPFILES { pFiles: header as u32, pt: std::mem::zeroed(), fNC: 0, fWide: 1 };
        std::ptr::copy_nonoverlapping(&df as *const DROPFILES as *const u8, p, header);
        std::ptr::copy_nonoverlapping(list.as_ptr() as *const u8, p.add(header), list.len() * 2);
        GlobalUnlock(mem);
        SetClipboardData(CF_HDROP as u32, mem as HANDLE);
        let effect = GlobalAlloc(GMEM_MOVEABLE, 4);
        let e = GlobalLock(effect) as *mut u32;
        *e = if cut { DROPEFFECT_MOVE } else { 1 };
        GlobalUnlock(effect);
        SetClipboardData(preferred_effect_format(), effect as HANDLE);
        CloseClipboard();
    }
    true
}
