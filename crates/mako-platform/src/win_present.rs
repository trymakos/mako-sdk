use std::cell::RefCell;
use std::time::Instant;

use mako_ui::MakoApp;
use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::Graphics::Gdi::HDC;

use crate::win_dib::{clear_window_region, present_layered_surface};
use crate::win_host::WinHostState;

pub(crate) struct PendingPresent {
    pub(crate) hwnd: HWND,
    pub(crate) mem_dc: HDC,
    pub(crate) dst_x: i32,
    pub(crate) dst_y: i32,
    pub(crate) width: i32,
    pub(crate) height: i32,
    pub(crate) full_update: bool,
    pub(crate) dirty_rc: RECT,
}

pub(crate) fn commit_present<A: MakoApp>(cell: &RefCell<WinHostState<A>>) {
    let pending = cell.borrow_mut().prepare_present();
    let Some(p) = pending else {
        return;
    };
    if p.full_update {
        clear_window_region(p.hwnd);
    }
    present_layered_surface(
        p.hwnd,
        p.mem_dc,
        p.dst_x,
        p.dst_y,
        p.width,
        p.height,
        (!p.full_update).then_some(&p.dirty_rc),
        p.full_update,
    );
    cell.borrow_mut()
        .policy
        .mark_frame_presented(Instant::now());
    if let Ok(state) = cell.try_borrow() {
        crate::win_a11y::sync(&state.session, state.scale, state.shadow_margin_dip());
    }
}
