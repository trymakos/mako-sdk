use std::ptr::null_mut;

use mako_ui::{HitZone, MakoApp};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::ScreenToClient;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    DefWindowProcW, DestroyWindow, GWLP_USERDATA, GetWindowLongPtrW, HTCAPTION, HTCLIENT,
    HTTRANSPARENT, PostQuitMessage, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOZORDER, SetWindowPos,
    WA_INACTIVE, WM_ACTIVATE, WM_CHAR, WM_CLOSE, WM_DESTROY, WM_DPICHANGED, WM_KEYDOWN,
    WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_NCHITTEST, WM_RBUTTONDOWN, WM_SIZE,
};

use crate::win_dib::clear_window_region;
use crate::win_host::WinHostState;
use crate::win_keys::{current_modifiers, map_char, map_keydown};

const WM_MOUSELEAVE: u32 = 0x02A3;
const SIZE_MINIMIZED: usize = 1;
const SIZE_RESTORED: usize = 0;

pub(crate) unsafe extern "system" fn wnd_proc<A: MakoApp>(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // SAFETY: Reads host pointer stored before `ShowWindow` and cleared before `state` drops.
    let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut WinHostState<A>;
    if ptr.is_null() {
        return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
    }
    // SAFETY: Single-threaded Win32 message pump grants exclusive access during `wnd_proc`.
    let state = unsafe { &mut *ptr };

    match msg {
        WM_NCHITTEST => {
            let mut pt = POINT {
                x: (lparam & 0xFFFF) as i16 as i32,
                y: ((lparam >> 16) & 0xFFFF) as i16 as i32,
            };
            // SAFETY: Converts screen-space pointer coordinates to client pixels.
            unsafe {
                ScreenToClient(hwnd, &mut pt);
            }
            match state
                .session
                .hit_zone(state.client_px_to_body_dip(pt.x, pt.y))
            {
                HitZone::Transparent => HTTRANSPARENT as LRESULT,
                HitZone::Caption => HTCAPTION as LRESULT,
                HitZone::Client => HTCLIENT as LRESULT,
            }
        }
        WM_MOUSEMOVE => {
            if !state.tracking_leave {
                let mut tme = TRACKMOUSEEVENT {
                    cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                // SAFETY: Subscribes to `WM_MOUSELEAVE` for this window.
                unsafe {
                    TrackMouseEvent(&mut tme);
                }
                state.tracking_leave = true;
            }
            let (x, y) = unpack_xy(lparam);
            if state
                .session
                .handle_pointer_move(state.client_px_to_body_dip(x, y))
            {
                state.needs_present = true;
            }
            0
        }
        WM_MOUSELEAVE => {
            state.tracking_leave = false;
            if state.session.handle_pointer_leave() {
                state.needs_present = true;
            }
            0
        }
        WM_LBUTTONDOWN => {
            let (x, y) = unpack_xy(lparam);
            // SAFETY: Captures pointer until `WM_LBUTTONUP`.
            unsafe {
                SetCapture(hwnd);
            }
            if state
                .session
                .handle_left_down(state.client_px_to_body_dip(x, y))
            {
                state.needs_present = true;
            }
            0
        }
        WM_LBUTTONUP => {
            let (x, y) = unpack_xy(lparam);
            // SAFETY: Releases capture acquired in `WM_LBUTTONDOWN`.
            unsafe {
                ReleaseCapture();
            }
            if state
                .session
                .handle_left_up(state.client_px_to_body_dip(x, y))
            {
                state.needs_present = true;
            }
            0
        }
        WM_RBUTTONDOWN => {
            let (x, y) = unpack_xy(lparam);
            if state
                .session
                .handle_right_click(state.client_px_to_body_dip(x, y))
            {
                state.needs_present = true;
            }
            0
        }
        WM_KEYDOWN => {
            if let Some(ev) = map_keydown(wparam as u16, current_modifiers())
                && state.session.handle_key(ev)
            {
                state.needs_present = true;
            }
            0
        }
        WM_CHAR => {
            if let Some(ev) = map_char(wparam as u32, current_modifiers())
                && state.session.handle_key(ev)
            {
                state.needs_present = true;
            }
            0
        }
        WM_ACTIVATE => {
            let active = (wparam & 0xFFFF) != WA_INACTIVE as usize;
            if state.session.set_active(active) {
                state.needs_present = true;
            }
            0
        }
        WM_DPICHANGED => {
            let new_dpi = (wparam & 0xFFFF) as u32;
            if new_dpi > 0 {
                state.scale = new_dpi as f32 / 96.0;
                clear_window_region(hwnd);
                state.force_full_present = true;
                state.needs_present = true;
                let (w, h) = state.frame_size_px(state.session.window_size());
                // SAFETY: Updates window bounds on DPI transition.
                unsafe {
                    SetWindowPos(
                        hwnd,
                        null_mut(),
                        0,
                        0,
                        w as i32,
                        h as i32,
                        SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
                    );
                }
            }
            0
        }
        WM_SIZE => {
            if wparam == SIZE_MINIMIZED {
                state.policy.set_minimized(true);
                state.run_idle_housekeeping();
            } else if wparam == SIZE_RESTORED {
                state.policy.set_minimized(false);
                clear_window_region(hwnd);
                state.force_full_present = true;
                state.needs_present = true;
            }
            0
        }
        WM_CLOSE => {
            // SAFETY: Destroys our own window on close request.
            unsafe {
                DestroyWindow(hwnd);
            }
            0
        }
        WM_DESTROY => {
            state.should_quit = true;
            // SAFETY: Ends the thread message loop.
            unsafe {
                PostQuitMessage(0);
            }
            0
        }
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
