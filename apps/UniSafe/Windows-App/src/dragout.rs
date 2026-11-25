//! Dragging files and folders out of the safe to Explorer (the desktop, a
//! folder): a normal Windows drag of the items on the safe's drive letter,
//! so Explorer copies them out itself. Only copying is offered; UniSafe then
//! asks whether to keep the originals, and removes them (for a move) only
//! after Windows has finished copying.

use std::os::windows::ffi::OsStrExt;
use std::path::PathBuf;

use windows::Win32::Foundation::{DRAGDROP_S_CANCEL, DRAGDROP_S_DROP, DRAGDROP_S_USEDEFAULTCURSORS, S_OK};
use windows::Win32::System::Com::{IBindCtx, IDataObject};
use windows::Win32::System::Ole::{DoDragDrop, IDropSource, IDropSource_Impl, DROPEFFECT, DROPEFFECT_COPY};
use windows::Win32::System::SystemServices::{MK_LBUTTON, MODIFIERKEYS_FLAGS};
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::{BHID_DataObject, IDataObjectAsyncCapability, ILFree, SHCreateShellItemArrayFromIDLists, SHParseDisplayName};
use windows::core::{BOOL, HRESULT, Interface, PCWSTR, implement};

#[implement(IDropSource)]
struct Source;

impl IDropSource_Impl for Source_Impl {
    fn QueryContinueDrag(&self, escape: BOOL, keys: MODIFIERKEYS_FLAGS) -> HRESULT {
        if escape.as_bool() {
            DRAGDROP_S_CANCEL
        } else if keys.0 & MK_LBUTTON.0 == 0 {
            DRAGDROP_S_DROP
        } else {
            S_OK
        }
    }

    fn GiveFeedback(&self, _effect: DROPEFFECT) -> HRESULT {
        DRAGDROP_S_USEDEFAULTCURSORS
    }
}

/// Items that were dropped outside, while Windows may still be copying them.
pub struct Dropped {
    data: IDataObject,
}

impl Dropped {
    /// Windows is still copying (in the background, with its own progress).
    pub fn copying(&self) -> bool {
        self.data
            .cast::<IDataObjectAsyncCapability>()
            .ok()
            .and_then(|a| unsafe { a.InOperation() }.ok())
            .is_some_and(|b| b.as_bool())
    }
}

/// Runs a Windows drag of `paths` (until the mouse button is let go).
/// Returns the drop if they were dropped somewhere that copied them.
pub fn drag_out(paths: &[PathBuf]) -> Result<Option<Dropped>, String> {
    let mut pidls: Vec<*const ITEMIDLIST> = Vec::new();
    let result = (|| -> windows::core::Result<Option<Dropped>> {
        for p in paths {
            let wide: Vec<u16> = p.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
            let mut pidl: *mut ITEMIDLIST = std::ptr::null_mut();
            // SAFETY: `wide` is a NUL-terminated path; the PIDL is freed below.
            unsafe { SHParseDisplayName(PCWSTR(wide.as_ptr()), None::<&IBindCtx>, &mut pidl, 0, None)? };
            pidls.push(pidl);
        }
        // SAFETY: valid PIDLs; COM is initialised on this (the window's) thread.
        unsafe {
            let items = SHCreateShellItemArrayFromIDLists(&pidls)?;
            let data: IDataObject = items.BindToHandler(None::<&IBindCtx>, &BHID_DataObject)?;
            let source: IDropSource = Source.into();
            let mut effect = DROPEFFECT(0);
            let hr = DoDragDrop(&data, &source, DROPEFFECT_COPY, &mut effect);
            Ok((hr == DRAGDROP_S_DROP && effect.0 & DROPEFFECT_COPY.0 != 0).then_some(Dropped { data }))
        }
    })();
    for p in pidls {
        // SAFETY: each came from SHParseDisplayName.
        unsafe { ILFree(Some(p)) };
    }
    result.map_err(|e| e.message())
}
