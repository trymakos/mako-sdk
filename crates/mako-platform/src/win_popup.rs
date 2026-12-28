use std::cell::RefCell;
use std::ptr::{null, null_mut};
use std::time::Instant;

use mako_core::{ColorMode, Point, Rect};
use mako_render_cpu::CpuRenderer;
use mako_theme::ThemeSpec;
use mako_ui::{MenuGeometry, MenuItem, PopupAnchor, PopupAnim, build_animated_popup_paint_list};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{BitBlt, ClientToScreen, GetDC, ReleaseDC, SRCCOPY};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{VK_DOWN, VK_ESCAPE, VK_RETURN, VK_UP};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GWLP_USERDATA, GetMessageW,
    GetWindowLongPtrW, IDC_ARROW, LoadCursorW, MSG, PM_REMOVE, PeekMessageW, PostQuitMessage,
    RegisterClassExW, SW_SHOW, SetForegroundWindow, SetWindowDisplayAffinity, SetWindowLongPtrW,
    ShowWindow, TranslateMessage, WA_INACTIVE, WDA_NONE, WM_ACTIVATE, WM_CANCELMODE, WM_KEYDOWN,
    WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_QUIT, WM_RBUTTONDOWN, WNDCLASSEXW,
    WS_EX_LAYERED, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

use crate::win_clock::{
    AnimClock, WaitableTimer, display_refresh_period, system_motion_preference,
};
use crate::win_dib::{DibSurface, clamp_to_work_area, present_layered_surface};

const POPUP_SHADOW_DIP: f32 = 20.0;

struct PopupState<'a, M> {
    geom: &'a MenuGeometry<M>,
    theme: &'a ThemeSpec,
    renderer: &'a mut CpuRenderer,
    dib: DibSurface,
    backdrop: Vec<u32>,
    scale: f32,
    win_x: i32,
    win_y: i32,
    hovered_row: Option<usize>,
    pressed_row: Option<usize>,
    anim: PopupAnim,
    result: Option<usize>,
    closed: bool,
    needs_present: bool,
}

impl<'a, M: Clone> PopupState<'a, M> {
    fn body_rect(&self) -> Rect {
        Rect::new(0.0, 0.0, self.geom.bounds.width, self.geom.bounds.height)
    }

    fn client_px_to_local_dip(&self, x_px: i32, y_px: i32) -> Point {
        Point::new(
            x_px as f32 / self.scale - POPUP_SHADOW_DIP,
            y_px as f32 / self.scale - POPUP_SHADOW_DIP,
        )
    }

    fn hit_row(&self, pt: Point) -> Option<usize> {
        let bx = self.geom.bounds.x;
        let by = self.geom.bounds.y;
        self.geom.rows.iter().position(|(r, item)| {
            if !matches!(item, MenuItem::Action { enabled: true, .. }) {
                return false;
            }
            let local = Rect::new(r.x - bx, r.y - by, r.width, r.height);
            local.contains(pt)
        })
    }

    fn step_focus(&mut self, delta: isize) {
        let enabled: Vec<usize> = self
            .geom
            .rows
            .iter()
            .enumerate()
            .filter_map(|(i, (_, item))| {
                matches!(item, MenuItem::Action { enabled: true, .. }).then_some(i)
            })
            .collect();
        if enabled.is_empty() {
            return;
        }
        let next = match self
            .hovered_row
            .and_then(|cur| enabled.iter().position(|&i| i == cur))
        {
            None => {
                if delta > 0 {
                    enabled[0]
                } else {
                    *enabled.last().unwrap()
                }
            }
            Some(pos) => {
                let len = enabled.len() as isize;
                enabled[(pos as isize + delta).rem_euclid(len) as usize]
            }
        };
        if self.hovered_row != Some(next) {
            self.hovered_row = Some(next);
            self.anim.set_hovered_row(self.geom, self.hovered_row);
            self.needs_present = true;
        }
    }

    fn render_buffer(&mut self) {
        self.needs_present = false;
        let total_w = self.dib.width();
        let total_h = self.dib.height();
        let (tw, th) = self.anim.open_progress();
        let full_w = self.geom.bounds.width;
        let full_h = self.geom.bounds.height;
        let cur_w = (full_w * tw).clamp(24.0, full_w);
        let cur_h = (full_h * th).clamp(20.0, full_h);
        let live_body = Rect::new((full_w - cur_w) * 0.5, 0.0, cur_w, cur_h);
        let dark = self.theme.mode == ColorMode::Dark;
        let pixels = self.dib.pixels_mut();
        pixels.copy_from_slice(&self.backdrop);
        self.renderer.paint_popup_outer_shadow(
            pixels,
            total_w,
            total_h,
            Point::new(POPUP_SHADOW_DIP, POPUP_SHADOW_DIP),
            live_body,
            self.theme
                .hints
                .menu_radius
                .min(cur_w * 0.5)
                .min(cur_h * 0.5),
            self.scale,
            dark,
        );

        let list =
            build_animated_popup_paint_list(self.geom, self.theme, self.hovered_row, &self.anim);
        let full_dirty = [Rect::new(
            0.0,
            0.0,
            total_w as f32 / self.scale,
            total_h as f32 / self.scale,
        )];
        self.renderer.render_into_bgra(
            pixels,
            total_w,
            total_h,
            Point::new(POPUP_SHADOW_DIP, POPUP_SHADOW_DIP),
            &list,
            &full_dirty,
            self.scale,
        );
    }
}

/// Opens a floating, screen-clamped Liquid Glass popup menu (`WS_EX_LAYERED` + `WDA_NONE`)
/// that freely escapes narrow parent windows and releases all temporary buffers on close.
pub(crate) fn show_glass_menu<M: Clone>(
    owner: HWND,
    owner_shadow_dip: f32,
    anchor: PopupAnchor,
    geom: &MenuGeometry<M>,
    theme: &ThemeSpec,
    scale: f32,
    renderer: &mut CpuRenderer,
) -> Option<usize> {
    let scale = scale.max(1.0);
    let body_w = geom.bounds.width;
    let body_h = geom.bounds.height;
    let total_w = ((body_w + POPUP_SHADOW_DIP * 2.0) * scale).round().max(1.0) as u32;
    let total_h = ((body_h + POPUP_SHADOW_DIP * 2.0) * scale).round().max(1.0) as u32;

    let (body_x_dip, body_y_dip) = match anchor {
        PopupAnchor::Cursor(p) => (p.x, p.y),
        PopupAnchor::BelowRect(r) => (r.right() - body_w, r.bottom() + 6.0),
    };
    let mut pt = POINT {
        x: ((body_x_dip + owner_shadow_dip) * scale).round() as i32,
        y: ((body_y_dip + owner_shadow_dip) * scale).round() as i32,
    };
    // SAFETY: Converts owner client pixel coordinates to screen coordinates.
    unsafe {
        ClientToScreen(owner, &mut pt);
    }
    let margin_px = (POPUP_SHADOW_DIP * scale).round() as i32;
    let (win_x, win_y) = clamp_to_work_area(
        owner,
        pt.x - margin_px,
        pt.y - margin_px,
        total_w as i32,
        total_h as i32,
    );

    let mut dib = DibSurface::new(total_w, total_h).ok()?;
    // Capture real screen pixels behind the popup once BEFORE showing it for true optical blur.
    // SAFETY: Copies desktop region into our own 32-bit DIB and releases the screen DC immediately.
    unsafe {
        let screen_dc = GetDC(null_mut());
        if !screen_dc.is_null() {
            BitBlt(
                dib.mem_dc(),
                0,
                0,
                total_w as i32,
                total_h as i32,
                screen_dc,
                win_x,
                win_y,
                SRCCOPY,
            );
            ReleaseDC(null_mut(), screen_dc);
        }
    }
    for px in dib.pixels_mut() {
        *px |= 0xFF00_0000;
    }
    let backdrop = dib.pixels_mut().to_vec();

    let class_name: Vec<u16> = "MakoGlassPopupMenuV2\0".encode_utf16().collect();
    // SAFETY: Registers ephemeral popup class and creates an owned layered popup window.
    let popup_hwnd = unsafe {
        let hinstance = GetModuleHandleW(null());
        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            style: 0,
            lpfnWndProc: Some(popup_wnd_proc::<M>),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinstance,
            hIcon: null_mut(),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hbrBackground: null_mut(),
            lpszMenuName: null(),
            lpszClassName: class_name.as_ptr(),
            hIconSm: null_mut(),
        };
        RegisterClassExW(&wc);
        CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            class_name.as_ptr(),
            null(),
            WS_POPUP,
            win_x,
            win_y,
            total_w as i32,
            total_h as i32,
            owner,
            null_mut(),
            hinstance,
            null(),
        )
    };
    if popup_hwnd.is_null() {
        return None;
    }

    // SAFETY: Enforces hard Mako invariant (`WDA_NONE`) on every popup surface.
    unsafe {
        SetWindowDisplayAffinity(popup_hwnd, WDA_NONE);
    }

    let state = RefCell::new(PopupState {
        geom,
        theme,
        renderer,
        dib,
        backdrop,
        scale,
        win_x,
        win_y,
        hovered_row: None,
        pressed_row: None,
        anim: PopupAnim::new(system_motion_preference()),
        result: None,
        closed: false,
        needs_present: true,
    });
    let state_ptr = std::ptr::from_ref(&state) as isize;
    // SAFETY: `state` lives on this stack frame until after `DestroyWindow(popup_hwnd)` below.
    unsafe {
        SetWindowLongPtrW(popup_hwnd, GWLP_USERDATA, state_ptr);
    }

    present_popup(popup_hwnd, &state);
    // SAFETY: Displays the layered popup and gives it keyboard/dismiss focus.
    unsafe {
        ShowWindow(popup_hwnd, SW_SHOW);
        SetForegroundWindow(popup_hwnd);
    }

    let timer = WaitableTimer::new();
    let period = display_refresh_period(owner);
    let mut anim_clock = AnimClock::default();
    let mut last_step: Option<Instant> = None;
    let mut msg: MSG = unsafe { std::mem::zeroed() };
    while !state.borrow().closed {
        let animating = state.borrow().anim.is_animating();
        if animating {
            let now = Instant::now();
            anim_clock.ensure_armed(now);
            if anim_clock.is_due(now) {
                let dt = last_step.replace(now).map_or(1.0 / 120.0, |p| {
                    now.saturating_duration_since(p)
                        .as_secs_f32()
                        .clamp(0.001, 0.05)
                });
                let still = state.borrow_mut().anim.step(dt);
                state.borrow_mut().needs_present = true;
                if still {
                    anim_clock.schedule_next(now, period);
                } else {
                    anim_clock.clear();
                    last_step = None;
                }
            }
        } else {
            anim_clock.clear();
            last_step = None;
        }
        if state.borrow().needs_present && !state.borrow().closed {
            present_popup(popup_hwnd, &state);
        }
        if state.borrow().closed {
            break;
        }

        if state.borrow().anim.is_animating()
            && let (Some(dur), Some(t)) = (anim_clock.remaining(Instant::now()), &timer)
        {
            t.wait_or_input(dur);
            // SAFETY: Drains pending popup input without blocking animation ticks.
            unsafe {
                while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                    if msg.message == WM_QUIT {
                        PostQuitMessage(msg.wParam as i32);
                        state.borrow_mut().closed = true;
                        break;
                    }
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
        } else {
            // Pure blocking wait: 0.00% CPU at rest.
            let r = unsafe { GetMessageW(&mut msg, null_mut(), 0, 0) };
            if r == 0 {
                unsafe {
                    PostQuitMessage(msg.wParam as i32);
                }
                break;
            }
            if r < 0 {
                break;
            }
            unsafe {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    }

    let chosen = state.borrow().result;
    // SAFETY: Detaches stack pointer before destroying popup HWND.
    unsafe {
        SetWindowLongPtrW(popup_hwnd, GWLP_USERDATA, 0);
        DestroyWindow(popup_hwnd);
    }
    chosen
}

fn present_popup<M: Clone>(hwnd: HWND, cell: &RefCell<PopupState<'_, M>>) {
    let (mem_dc, x, y, w, h) = {
        let mut s = cell.borrow_mut();
        s.render_buffer();
        (
            s.dib.mem_dc(),
            s.win_x,
            s.win_y,
            s.dib.width() as i32,
            s.dib.height() as i32,
        )
    };
    present_layered_surface(hwnd, mem_dc, x, y, w, h, None, false);
}

unsafe extern "system" fn popup_wnd_proc<M: Clone>(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let ptr =
        unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const RefCell<PopupState<'_, M>>;
    if ptr.is_null() {
        return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
    }
    let cell = unsafe { &*ptr };

    match msg {
        WM_MOUSEMOVE => {
            let (x, y) = unpack_xy(lparam);
            if let Ok(mut s) = cell.try_borrow_mut()
                && s.anim.interactive()
            {
                let pt = s.client_px_to_local_dip(x, y);
                let hit = s.hit_row(pt);
                if s.hovered_row != hit {
                    let geom = s.geom;
                    s.hovered_row = hit;
                    s.anim.set_hovered_row(geom, hit);
                    s.needs_present = true;
                }
            }
            0
        }
        WM_LBUTTONDOWN => {
            let (x, y) = unpack_xy(lparam);
            if let Ok(mut s) = cell.try_borrow_mut() {
                let pt = s.client_px_to_local_dip(x, y);
                if !s.body_rect().contains(pt) {
                    s.closed = true;
                } else {
                    s.pressed_row = s.hit_row(pt);
                }
            }
            0
        }
        WM_LBUTTONUP => {
            let (x, y) = unpack_xy(lparam);
            if let Ok(mut s) = cell.try_borrow_mut() {
                let pt = s.client_px_to_local_dip(x, y);
                if let Some(hit) = s.hit_row(pt)
                    && (s.pressed_row.is_none() || s.pressed_row == Some(hit))
                {
                    s.result = Some(hit);
                    s.closed = true;
                } else {
                    s.closed = true;
                }
            }
            0
        }
        WM_RBUTTONDOWN => {
            if let Ok(mut s) = cell.try_borrow_mut() {
                s.closed = true;
            }
            0
        }
        WM_KEYDOWN => {
            if let Ok(mut s) = cell.try_borrow_mut() {
                match wparam as u16 {
                    VK_ESCAPE => s.closed = true,
                    VK_DOWN => s.step_focus(1),
                    VK_UP => s.step_focus(-1),
                    VK_RETURN => {
                        s.result = s.hovered_row;
                        s.closed = true;
                    }
                    _ => {}
                }
            }
            0
        }
        WM_ACTIVATE => {
            if (wparam & 0xFFFF) == WA_INACTIVE as usize
                && let Ok(mut s) = cell.try_borrow_mut()
            {
                s.closed = true;
            }
            0
        }
        WM_CANCELMODE => {
            if let Ok(mut s) = cell.try_borrow_mut() {
                s.closed = true;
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
