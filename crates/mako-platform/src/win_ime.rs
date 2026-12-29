//! IMM32 inline composition for the layered Windows host.
//!
//! The app draws the composition string inline; the default composition window is suppressed and
//! the native candidate window is positioned at the caret. Result strings are committed into the
//! focused `TextField` through the UI-thread `UiSession`.

use std::cell::RefCell;
use std::ptr::null_mut;

use mako_ui::MakoApp;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::UI::Input::Ime::{
    CANDIDATEFORM, CFS_CANDIDATEPOS, CFS_POINT, COMPOSITIONFORM, GCS_COMPSTR, GCS_RESULTSTR,
    ISC_SHOWUICOMPOSITIONWINDOW, ImmGetCompositionStringW, ImmGetContext, ImmReleaseContext,
    ImmSetCandidateWindow, ImmSetCompositionWindow,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    DefWindowProcW, WM_IME_CHAR, WM_IME_COMPOSITION, WM_IME_ENDCOMPOSITION, WM_IME_SETCONTEXT,
    WM_IME_STARTCOMPOSITION,
};

use crate::win_host::WinHostState;

pub(crate) fn handle<A: MakoApp>(
    cell: &RefCell<WinHostState<A>>,
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_IME_SETCONTEXT => {
            let masked = (lparam as usize & !(ISC_SHOWUICOMPOSITIONWINDOW as usize)) as isize;
            // SAFETY: Standard IME set-context handling with the default composition UI masked out.
            unsafe { DefWindowProcW(hwnd, msg, wparam, masked) }
        }
        WM_IME_STARTCOMPOSITION | WM_IME_CHAR => 0,
        WM_IME_ENDCOMPOSITION => {
            if let Ok(mut state) = cell.try_borrow_mut()
                && state.session.cancel_ime_preedit()
            {
                state.needs_present = true;
            }
            0
        }
        WM_IME_COMPOSITION => composition(cell, hwnd, lparam as u32),
        _ => 0,
    }
}

fn composition<A: MakoApp>(cell: &RefCell<WinHostState<A>>, hwnd: HWND, flags: u32) -> LRESULT {
    // SAFETY: Runs on the UI thread that owns `hwnd`; the context is released before returning.
    let himc = unsafe { ImmGetContext(hwnd) };
    if himc.is_null() {
        return 0;
    }
    let result = if flags & GCS_RESULTSTR != 0 {
        composition_string(himc, GCS_RESULTSTR)
    } else {
        None
    };
    let comp = if flags & GCS_COMPSTR != 0 {
        composition_string(himc, GCS_COMPSTR)
    } else {
        None
    };

    let mut caret_body = None;
    if let Ok(mut state) = cell.try_borrow_mut() {
        let mut changed = false;
        if let Some(text) = result.filter(|text| !text.is_empty()) {
            changed |= state.session.commit_ime_text(&text);
        }
        if flags & GCS_COMPSTR != 0 {
            let text = comp.unwrap_or_default();
            if state.session.ime_preedit() != Some(text.as_str()) {
                changed |= state.session.set_ime_preedit(text);
            }
        } else if flags & GCS_RESULTSTR != 0 {
            changed |= state.session.cancel_ime_preedit();
        }
        if changed {
            state.needs_present = true;
        }
        caret_body = state.session.ime_caret_point();
    }

    let geometry = if let Some((x, y, height)) = caret_body {
        cell.try_borrow().ok().map(|state| {
            let margin = state.shadow_margin_dip();
            let scale = state.scale;
            let point = |px: f32, py: f32| POINT {
                x: ((px + margin) * scale).round() as i32,
                y: ((py + margin) * scale).round() as i32,
            };
            (point(x, y), point(x, y + height + 2.0))
        })
    } else {
        None
    };

    if let Some((caret_pos, candidate_pos)) = geometry {
        let empty = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        let form = COMPOSITIONFORM {
            dwStyle: CFS_POINT,
            ptCurrentPos: caret_pos,
            rcArea: empty,
        };
        let candidate = CANDIDATEFORM {
            dwIndex: 0,
            dwStyle: CFS_CANDIDATEPOS,
            ptCurrentPos: candidate_pos,
            rcArea: empty,
        };
        // SAFETY: Both forms are valid and `himc` belongs to this window on this thread.
        unsafe {
            ImmSetCompositionWindow(himc, &form);
            ImmSetCandidateWindow(himc, &candidate);
        }
    }

    // SAFETY: Releases the IMM context acquired at the start of this handler.
    unsafe {
        ImmReleaseContext(hwnd, himc);
    }
    0
}

fn composition_string(himc: *mut core::ffi::c_void, flag: u32) -> Option<String> {
    // SAFETY: A null buffer with zero length asks IMM32 for the required byte length.
    let bytes = unsafe { ImmGetCompositionStringW(himc, flag, null_mut(), 0) };
    if bytes <= 0 {
        return None;
    }
    let mut units = vec![0u16; bytes as usize / 2];
    // SAFETY: Writes at most `bytes` bytes into the `u16` buffer sized from that length.
    let copied =
        unsafe { ImmGetCompositionStringW(himc, flag, units.as_mut_ptr().cast(), bytes as u32) };
    if copied <= 0 {
        return None;
    }
    units.truncate((copied as usize / 2).min(units.len()));
    Some(String::from_utf16_lossy(&units))
}
