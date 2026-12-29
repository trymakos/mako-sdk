use std::cell::RefCell;
use std::ptr::null_mut;

use mako_ui::{HitZone, MakoApp};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::ScreenToClient;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    DefWindowProcW, DestroyWindow, GWLP_USERDATA, GetWindowLongPtrW, HTCAPTION, HTCLIENT,
    HTTRANSPARENT, PostQuitMessage, SWP_NOACTIVATE, SWP_NOZORDER, SetWindowPos, WA_INACTIVE,
    WM_ACTIVATE, WM_CAPTURECHANGED, WM_CHAR, WM_CLOSE, WM_CONTEXTMENU, WM_DESTROY, WM_DPICHANGED,
    WM_ENTERSIZEMOVE, WM_EXITSIZEMOVE, WM_GETMINMAXINFO, WM_IME_CHAR, WM_IME_COMPOSITION,
    WM_IME_ENDCOMPOSITION, WM_IME_SETCONTEXT, WM_IME_STARTCOMPOSITION, WM_KEYDOWN, WM_LBUTTONDOWN,
    WM_LBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_NCCALCSIZE, WM_NCHITTEST, WM_NCRBUTTONDOWN,
    WM_NCRBUTTONUP, WM_RBUTTONDOWN, WM_SIZE,
};

use crate::win_a11y::{WM_APP_A11Y, drain_actions};
use crate::win_dib::clear_window_region;
use crate::win_host::WinHostState;
use crate::win_keys::{current_modifiers, map_char, map_keydown};
use crate::win_resize;

const WM_MOUSELEAVE: u32 = 0x02A3;
const SIZE_MINIMIZED: usize = 1;
const SIZE_RESTORED: usize = 0;

pub(crate) unsafe extern "system" fn wnd_proc<A: MakoApp>(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_NCCALCSIZE && wparam != 0 {
        return 0;
    }
    // SAFETY: Reads the `Box<RefCell<WinHostState<A>>>` pointer attached in `run_windows_app`
    // and zeroed before `Box::from_raw` frees it on exit.
    let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const RefCell<WinHostState<A>>;
    if ptr.is_null() {
        return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
    }
    // SAFETY: `ptr` lives on the heap for the entire message-loop lifetime and is only touched
    // on this UI thread; `RefCell` enforces dynamic borrow safety across Win32 re-entrancy.
    let cell = unsafe { &*ptr };

    match msg {
        WM_NCHITTEST => {
            let mut pt = POINT {
                x: unpack_xy(lparam).0,
                y: unpack_xy(lparam).1,
            };
            // SAFETY: Converts screen-space cursor coordinates to window client pixels.
            unsafe {
                ScreenToClient(hwnd, &mut pt);
            }
            let Ok(state) = cell.try_borrow() else {
                return HTCLIENT as LRESULT;
            };
            let body_pt = state.client_px_to_body_dip(pt.x, pt.y);
            let zone = state.session.hit_zone(body_pt);
            if zone == HitZone::Transparent {
                return HTTRANSPARENT as LRESULT;
            }
            if let Some(code) = win_resize::hit_test(
                state.session.resizable(),
                body_pt,
                state.session.window_size(),
            ) {
                return code as LRESULT;
            }
            match zone {
                HitZone::Caption => HTCAPTION as LRESULT,
                _ => HTCLIENT as LRESULT,
            }
        }
        WM_GETMINMAXINFO => {
            if let Ok(state) = cell.try_borrow() {
                win_resize::apply_min_size(
                    lparam,
                    state.session.min_size(),
                    state.scale,
                    state.shadow_margin_dip(),
                );
            }
            0
        }
        WM_ENTERSIZEMOVE | WM_EXITSIZEMOVE => {
            if let Ok(mut state) = cell.try_borrow_mut() {
                state.in_user_resize = msg == WM_ENTERSIZEMOVE;
            }
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        WM_MOUSEMOVE => {
            let (x, y) = unpack_xy(lparam);
            let need_track = {
                let Ok(mut state) = cell.try_borrow_mut() else {
                    return 0;
                };
                let track = !state.tracking_leave;
                state.tracking_leave = true;
                let body_pt = state.client_px_to_body_dip(x, y);
                if state.session.handle_pointer_move(body_pt) {
                    state.needs_present = true;
                }
                track
            };
            if need_track {
                let mut tme = TRACKMOUSEEVENT {
                    cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                // SAFETY: Subscribes to `WM_MOUSELEAVE` after releasing `RefMut`.
                unsafe {
                    TrackMouseEvent(&mut tme);
                }
            }
            0
        }
        WM_MOUSELEAVE => {
            if let Ok(mut state) = cell.try_borrow_mut() {
                state.tracking_leave = false;
                if state.session.handle_pointer_leave() {
                    state.needs_present = true;
                }
            }
            0
        }
        WM_MOUSEWHEEL => {
            let delta = ((wparam >> 16) as i16) as f32 / 120.0;
            let mut pt = POINT {
                x: unpack_xy(lparam).0,
                y: unpack_xy(lparam).1,
            };
            // SAFETY: Converts screen-space wheel cursor coordinates into client pixels.
            unsafe {
                ScreenToClient(hwnd, &mut pt);
            }
            if let Ok(mut state) = cell.try_borrow_mut() {
                let body_pt = state.client_px_to_body_dip(pt.x, pt.y);
                if state.session.handle_scroll(body_pt, delta * 1.5) {
                    state.needs_present = true;
                }
            }
            0
        }
        WM_LBUTTONDOWN => {
            let (x, y) = unpack_xy(lparam);
            // SAFETY: Capture is acquired with NO active `RefMut` borrow on `cell`.
            unsafe {
                SetCapture(hwnd);
            }
            if let Ok(mut state) = cell.try_borrow_mut() {
                let body_pt = state.client_px_to_body_dip(x, y);
                if state.session.handle_left_down(body_pt) {
                    state.needs_present = true;
                }
            }
            0
        }
        WM_LBUTTONUP => {
            let (x, y) = unpack_xy(lparam);
            if let Ok(mut state) = cell.try_borrow_mut() {
                let body_pt = state.client_px_to_body_dip(x, y);
                if state.session.handle_left_up(body_pt) {
                    state.needs_present = true;
                }
            }
            // SAFETY: `RefMut` is dropped BEFORE `ReleaseCapture`, which synchronously fires `WM_CAPTURECHANGED`.
            unsafe {
                ReleaseCapture();
            }
            0
        }
        WM_CAPTURECHANGED => {
            if let Ok(mut state) = cell.try_borrow_mut()
                && state.session.cancel_pointer_press()
            {
                state.needs_present = true;
            }
            0
        }
        WM_RBUTTONDOWN => {
            let (x, y) = unpack_xy(lparam);
            if let Ok(mut state) = cell.try_borrow_mut() {
                let body_pt = state.client_px_to_body_dip(x, y);
                if state.session.handle_right_click(body_pt) {
                    state.needs_present = true;
                }
            }
            0
        }
        WM_NCRBUTTONDOWN | WM_CONTEXTMENU => 0,
        WM_NCRBUTTONUP => {
            let mut pt = POINT {
                x: unpack_xy(lparam).0,
                y: unpack_xy(lparam).1,
            };
            // SAFETY: Converts header right-click screen coordinates into window client pixels.
            unsafe {
                ScreenToClient(hwnd, &mut pt);
            }
            if let Ok(mut state) = cell.try_borrow_mut() {
                let body_pt = state.client_px_to_body_dip(pt.x, pt.y);
                if state.session.handle_right_click(body_pt) {
                    state.needs_present = true;
                }
            }
            0
        }
        WM_KEYDOWN => {
            if let Some(ev) = map_keydown(wparam as u16, current_modifiers())
                && let Ok(mut state) = cell.try_borrow_mut()
                && state.session.handle_key(ev)
            {
                state.needs_present = true;
            }
            0
        }
        WM_CHAR => {
            if let Some(ev) = map_char(wparam as u32, current_modifiers())
                && let Ok(mut state) = cell.try_borrow_mut()
                && state.session.handle_key(ev)
            {
                state.needs_present = true;
            }
            0
        }
        WM_ACTIVATE => {
            let active = (wparam & 0xFFFF) != WA_INACTIVE as usize;
            if let Ok(mut state) = cell.try_borrow_mut()
                && state.session.set_active(active)
            {
                state.needs_present = true;
            }
            0
        }
        WM_DPICHANGED => {
            let new_dpi = (wparam & 0xFFFF) as u32;
            let suggested = if lparam != 0 {
                // SAFETY: `lparam` on `WM_DPICHANGED` is a valid pointer to the OS-suggested `RECT`.
                Some(unsafe { *(lparam as *const RECT) })
            } else {
                None
            };
            let next_bounds = if new_dpi > 0 {
                if let Ok(mut state) = cell.try_borrow_mut() {
                    state.scale = new_dpi as f32 / 96.0;
                    state.force_full_present = true;
                    state.needs_present = true;
                    let (w, h) = state.frame_size_px(state.session.window_size());
                    Some((suggested, w as i32, h as i32))
                } else {
                    None
                }
            } else {
                None
            };
            if let Some((rect, w, h)) = next_bounds {
                clear_window_region(hwnd);
                let (x, y) = rect.map_or((0, 0), |r| (r.left, r.top));
                // SAFETY: `RefMut` is dropped before `SetWindowPos`.
                unsafe {
                    SetWindowPos(hwnd, null_mut(), x, y, w, h, SWP_NOZORDER | SWP_NOACTIVATE);
                }
            }
            0
        }
        WM_SIZE => {
            if let Ok(state) = cell.try_borrow()
                && state.resizing_sync
            {
                return 0;
            }
            if wparam == SIZE_MINIMIZED {
                if let Ok(mut state) = cell.try_borrow_mut() {
                    state.policy.set_minimized(true);
                    state.run_idle_housekeeping();
                }
            } else if wparam == SIZE_RESTORED {
                clear_window_region(hwnd);
                let mut user_resize = false;
                if let Ok(mut state) = cell.try_borrow_mut() {
                    state.policy.set_minimized(false);
                    state.force_full_present = true;
                    state.needs_present = true;
                    if state.in_user_resize {
                        let width = (lparam & 0xFFFF) as i32;
                        let height = ((lparam >> 16) & 0xFFFF) as i32;
                        let body = win_resize::body_size_from_client(
                            width,
                            height,
                            state.scale,
                            state.shadow_margin_dip(),
                        );
                        state.session.set_window_size(body);
                        state.resizing_sync = true;
                        user_resize = true;
                    }
                }
                if user_resize {
                    crate::win_present::commit_present(cell);
                    if let Ok(mut state) = cell.try_borrow_mut() {
                        state.resizing_sync = false;
                    }
                }
            }
            0
        }
        WM_CLOSE => {
            // SAFETY: No `RefMut` borrow held across `DestroyWindow`.
            unsafe {
                DestroyWindow(hwnd);
            }
            0
        }
        WM_DESTROY => {
            if let Ok(mut state) = cell.try_borrow_mut() {
                state.should_quit = true;
            }
            // SAFETY: Ends the thread message loop.
            unsafe {
                PostQuitMessage(0);
            }
            0
        }
        WM_APP_A11Y => {
            if let Ok(mut state) = cell.try_borrow_mut()
                && drain_actions(&mut state.session, hwnd)
            {
                state.needs_present = true;
            }
            0
        }
        WM_IME_SETCONTEXT
        | WM_IME_STARTCOMPOSITION
        | WM_IME_COMPOSITION
        | WM_IME_ENDCOMPOSITION
        | WM_IME_CHAR => crate::win_ime::handle(cell, hwnd, msg, wparam, lparam),
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

#[inline]
fn unpack_xy(lparam: LPARAM) -> (i32, i32) {
    (
        (lparam & 0xFFFF) as i16 as i32,
        ((lparam >> 16) & 0xFFFF) as i16 as i32,
    )
}
