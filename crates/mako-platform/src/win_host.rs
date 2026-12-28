use std::cell::RefCell;
use std::ptr::{null, null_mut};
use std::time::Instant;

use mako_core::{Point, Rect, Size};
use mako_render_cpu::CpuRenderer;
use mako_ui::{Command, MakoApp, UiSession};
use windows_sys::Win32::Foundation::{HWND, POINT, RECT, SIZE};
use windows_sys::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BLENDFUNCTION, GetDC, ReleaseDC,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, DispatchMessageW, GWLP_USERDATA, GetWindowRect, IDC_ARROW,
    LoadCursorW, MSG, MWMO_INPUTAVAILABLE, MsgWaitForMultipleObjectsEx, PM_REMOVE, PeekMessageW,
    QS_ALLINPUT, RegisterClassExW, SPI_GETWORKAREA, SW_MINIMIZE, SW_SHOW, SWP_NOACTIVATE,
    SWP_NOZORDER, SetWindowDisplayAffinity, SetWindowLongPtrW, SetWindowPos, ShowWindow,
    SystemParametersInfoW, TranslateMessage, ULW_ALPHA, UPDATELAYEREDWINDOWINFO,
    UpdateLayeredWindowIndirect, WDA_NONE, WM_QUIT, WNDCLASSEXW, WS_EX_APPWINDOW, WS_EX_LAYERED,
    WS_MINIMIZEBOX, WS_POPUP, WS_SYSMENU,
};

use crate::RunConfig;
use crate::idle_policy::IdleMemoryPolicy;
use crate::win_dib::{
    DibSurface, clamp_to_work_area, clear_window_region, enable_per_monitor_v2,
    read_clipboard_text, settle_memory, write_clipboard_text,
};
use crate::win_popup::show_glass_menu;
use crate::win_proc::wnd_proc;

pub(crate) struct WinHostState<A: MakoApp> {
    pub(crate) hwnd: HWND,
    pub(crate) session: UiSession<A>,
    pub(crate) renderer: CpuRenderer,
    pub(crate) dib: Option<DibSurface>,
    pub(crate) policy: IdleMemoryPolicy,
    pub(crate) scale: f32,
    pub(crate) tracking_leave: bool,
    pub(crate) needs_present: bool,
    pub(crate) force_full_present: bool,
    pub(crate) should_quit: bool,
}

struct PendingPresent {
    hwnd: HWND,
    mem_dc: windows_sys::Win32::Graphics::Gdi::HDC,
    dst_x: i32,
    dst_y: i32,
    width: i32,
    height: i32,
    full_update: bool,
    dirty_rc: RECT,
}

impl<A: MakoApp> WinHostState<A> {
    pub(crate) fn shadow_margin_dip(&self) -> f32 {
        self.session.theme().chrome.shadow_margin
    }

    pub(crate) fn frame_size_px(&self, body: Size) -> (u32, u32) {
        let m = self.shadow_margin_dip();
        let w = ((body.width + m * 2.0) * self.scale).round().max(1.0) as u32;
        let h = ((body.height + m * 2.0) * self.scale).round().max(1.0) as u32;
        (w, h)
    }

    pub(crate) fn client_px_to_body_dip(&self, x_px: i32, y_px: i32) -> Point {
        let m = self.shadow_margin_dip();
        Point::new(x_px as f32 / self.scale - m, y_px as f32 / self.scale - m)
    }

    fn prepare_present(&mut self) -> Option<PendingPresent> {
        if !self.needs_present || self.policy.is_minimized() || self.should_quit {
            return None;
        }
        self.needs_present = false;
        if self.force_full_present {
            self.session.invalidate_full_frame();
            self.force_full_present = false;
        }

        let frame = self.session.render_frame();
        let (total_w, total_h) = self.frame_size_px(frame.paint_list.size);
        let m = self.shadow_margin_dip();

        let resized = self
            .dib
            .as_ref()
            .is_none_or(|d| d.width() != total_w || d.height() != total_h);
        if resized {
            self.dib = DibSurface::new(total_w, total_h).ok();
        }
        let full_update = resized || frame.shadow_dirty;

        let dirty_frame_rects: Vec<Rect> = if full_update {
            vec![Rect::new(
                0.0,
                0.0,
                total_w as f32 / self.scale,
                total_h as f32 / self.scale,
            )]
        } else if frame.dirty_rects.is_empty() {
            return None;
        } else {
            frame
                .dirty_rects
                .iter()
                .map(|r| Rect::new(r.x + m, r.y + m, r.width, r.height))
                .collect()
        };

        let dib = self.dib.as_mut()?;
        self.renderer.set_quality(self.session.theme().quality);
        self.renderer.render_into_bgra(
            dib.pixels_mut(),
            total_w,
            total_h,
            Point::new(m, m),
            &frame.paint_list,
            &dirty_frame_rects,
            self.scale,
        );

        let mut dirty_union = Rect::ZERO;
        for r in &dirty_frame_rects {
            dirty_union = dirty_union.union(*r);
        }
        let dirty_rc = RECT {
            left: ((dirty_union.x * self.scale).floor() as i32).clamp(0, total_w as i32),
            top: ((dirty_union.y * self.scale).floor() as i32).clamp(0, total_h as i32),
            right: ((dirty_union.right() * self.scale).ceil() as i32).clamp(0, total_w as i32),
            bottom: ((dirty_union.bottom() * self.scale).ceil() as i32).clamp(0, total_h as i32),
        };

        let mut win_rc = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        // SAFETY: Reads current top-left screen position of our own HWND.
        unsafe {
            GetWindowRect(self.hwnd, &mut win_rc);
        }
        let (dst_x, dst_y) = if resized {
            clamp_to_work_area(
                self.hwnd,
                win_rc.left,
                win_rc.top,
                total_w as i32,
                total_h as i32,
            )
        } else {
            (win_rc.left, win_rc.top)
        };

        Some(PendingPresent {
            hwnd: self.hwnd,
            mem_dc: dib.mem_dc(),
            dst_x,
            dst_y,
            width: total_w as i32,
            height: total_h as i32,
            full_update,
            dirty_rc,
        })
    }

    pub(crate) fn run_idle_housekeeping(&mut self) {
        let now = Instant::now();
        let mut trimmed = false;
        if self.policy.should_release_dib(now) {
            self.dib = None;
            self.renderer.release_idle_caches();
            self.policy.mark_dib_released();
            self.force_full_present = true;
            trimmed = true;
        }
        if self.policy.should_startup_trim(now) {
            self.policy.mark_startup_trim_done();
            trimmed = true;
        }
        if trimmed {
            settle_memory();
        }
    }
}

fn commit_present<A: MakoApp>(cell: &RefCell<WinHostState<A>>) {
    let pending = cell.borrow_mut().prepare_present();
    let Some(p) = pending else {
        return;
    };
    if p.full_update {
        clear_window_region(p.hwnd);
    }
    let dst_pt = POINT {
        x: p.dst_x,
        y: p.dst_y,
    };
    let src_pt = POINT { x: 0, y: 0 };
    let size = SIZE {
        cx: p.width,
        cy: p.height,
    };
    let blend = BLENDFUNCTION {
        BlendOp: AC_SRC_OVER as u8,
        BlendFlags: 0,
        SourceConstantAlpha: 255,
        AlphaFormat: AC_SRC_ALPHA as u8,
    };
    // SAFETY: No `RefMut` borrow is held; passes screen DC to `UpdateLayeredWindowIndirect` and releases it immediately.
    unsafe {
        let screen_dc = GetDC(null_mut());
        let info = UPDATELAYEREDWINDOWINFO {
            cbSize: size_of::<UPDATELAYEREDWINDOWINFO>() as u32,
            hdcDst: screen_dc,
            pptDst: &dst_pt,
            psize: &size,
            hdcSrc: p.mem_dc,
            pptSrc: &src_pt,
            crKey: 0,
            pblend: &blend,
            dwFlags: ULW_ALPHA,
            prcDirty: if p.full_update { null() } else { &p.dirty_rc },
        };
        let ok = UpdateLayeredWindowIndirect(p.hwnd, &info);
        if ok == 0 && p.full_update {
            SetWindowPos(
                p.hwnd,
                null_mut(),
                p.dst_x,
                p.dst_y,
                p.width,
                p.height,
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
            clear_window_region(p.hwnd);
            UpdateLayeredWindowIndirect(p.hwnd, &info);
        }
        if !screen_dc.is_null() {
            ReleaseDC(null_mut(), screen_dc);
        }
    }
    cell.borrow_mut()
        .policy
        .mark_frame_presented(Instant::now());
}

fn maybe_show_popup<A: MakoApp>(cell: &RefCell<WinHostState<A>>) {
    let popup_req = {
        let mut s = cell.borrow_mut();
        s.session.open_popup().map(|(anchor, geom)| {
            let renderer = std::mem::take(&mut s.renderer);
            (
                s.hwnd,
                s.shadow_margin_dip(),
                anchor,
                geom,
                *s.session.theme(),
                s.scale,
                renderer,
            )
        })
    };
    let Some((owner, owner_shadow, anchor, geom, theme, scale, mut renderer)) = popup_req else {
        return;
    };
    renderer.set_quality(theme.quality);
    let chosen = show_glass_menu(
        owner,
        owner_shadow,
        anchor,
        &geom,
        &theme,
        scale,
        &mut renderer,
    );
    let mut s = cell.borrow_mut();
    s.renderer = renderer;
    match chosen {
        Some(idx) => {
            s.session.select_popup_row(idx);
        }
        None => {
            s.session.dismiss_popup();
        }
    }
    s.needs_present = true;
}

fn drain_commands<A: MakoApp>(cell: &RefCell<WinHostState<A>>) {
    let (hwnd, cmds) = {
        let mut state = cell.borrow_mut();
        (state.hwnd, state.session.take_commands())
    };
    // Execute Win32 side effects with NO active `RefMut` borrow so re-entrant messages are safe.
    for cmd in cmds {
        match cmd {
            Command::SetClipboard(text) => write_clipboard_text(&text),
            Command::RequestPaste => {
                if let Some(text) = read_clipboard_text() {
                    let mut state = cell.borrow_mut();
                    if state.session.handle_paste(text) {
                        state.needs_present = true;
                    }
                }
            }
            Command::Minimize => {
                // SAFETY: Minimizes our own top-level HWND with no `RefMut` held.
                unsafe {
                    ShowWindow(hwnd, SW_MINIMIZE);
                }
            }
            Command::Quit => {
                cell.borrow_mut().should_quit = true;
                // SAFETY: Destroys our own top-level HWND with no `RefMut` held.
                unsafe {
                    DestroyWindow(hwnd);
                }
            }
            Command::SetTheme(_) | Command::SetColorMode(_) | Command::SetQuality(_) => {}
        }
    }
}

pub(crate) fn run_windows_app<A: MakoApp + 'static>(
    app: A,
    config: RunConfig,
) -> Result<(), String> {
    enable_per_monitor_v2();
    let class_name: Vec<u16> = "MakoLayeredWindowV2\0".encode_utf16().collect();
    let mut session = UiSession::new(
        app,
        config.theme,
        config.mode,
        config.quality,
        config.locale,
    );
    session.set_external_popup(true);
    let title: Vec<u16> = session
        .title()
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();

    // SAFETY: Registers window class and creates our top-level WS_EX_LAYERED HWND.
    let hwnd = unsafe {
        let hinstance = GetModuleHandleW(null());
        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            style: 0,
            lpfnWndProc: Some(wnd_proc::<A>),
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
            WS_EX_LAYERED | WS_EX_APPWINDOW,
            class_name.as_ptr(),
            title.as_ptr(),
            WS_POPUP | WS_MINIMIZEBOX | WS_SYSMENU,
            0,
            0,
            1,
            1,
            null_mut(),
            null_mut(),
            hinstance,
            null(),
        )
    };
    if hwnd.is_null() {
        return Err("CreateWindowExW failed".into());
    }

    // SAFETY: Enforces `WDA_NONE`, reads real DPI scale, and centers window at scaled physical bounds.
    let scale = unsafe {
        SetWindowDisplayAffinity(hwnd, WDA_NONE);
        let dpi = GetDpiForWindow(hwnd);
        let scale = if dpi > 0 { dpi as f32 / 96.0 } else { 1.0 };
        let mut work = RECT {
            left: 0,
            top: 0,
            right: 1280,
            bottom: 720,
        };
        SystemParametersInfoW(SPI_GETWORKAREA, 0, std::ptr::from_mut(&mut work).cast(), 0);
        let init_body = session.window_size();
        let m = session.theme().chrome.shadow_margin;
        let w = ((init_body.width + m * 2.0) * scale).round() as i32;
        let h = ((init_body.height + m * 2.0) * scale).round() as i32;
        let x = work.left + ((work.right - work.left) - w) / 2;
        let y = work.top + ((work.bottom - work.top) - h) / 2;
        SetWindowPos(hwnd, null_mut(), x, y, w, h, SWP_NOZORDER | SWP_NOACTIVATE);
        scale
    };

    let raw_cell = Box::into_raw(Box::new(RefCell::new(WinHostState {
        hwnd,
        session,
        renderer: CpuRenderer::new(),
        dib: None,
        policy: IdleMemoryPolicy::new(Instant::now()),
        scale,
        tracking_leave: false,
        needs_present: true,
        force_full_present: true,
        should_quit: false,
    })));
    // SAFETY: `raw_cell` remains valid on the heap until `GWLP_USERDATA` is zeroed and `Box::from_raw` runs below.
    unsafe {
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, raw_cell as isize);
        ShowWindow(hwnd, SW_SHOW);
    }
    let cell = unsafe { &*raw_cell };

    commit_present(cell);

    let mut msg: MSG = unsafe { std::mem::zeroed() };
    loop {
        let mut quit_received = false;
        // SAFETY: Standard Win32 message drain with zero borrows held on `cell`.
        unsafe {
            while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                if msg.message == WM_QUIT {
                    quit_received = true;
                    break;
                }
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        if quit_received {
            break;
        }
        drain_commands(cell);
        commit_present(cell);
        maybe_show_popup(cell);
        drain_commands(cell);
        commit_present(cell);
        cell.borrow_mut().run_idle_housekeeping();
        if cell.borrow().should_quit {
            break;
        }

        let timeout_ms = match cell.borrow().policy.next_deadline() {
            Some(deadline) => deadline
                .saturating_duration_since(Instant::now())
                .as_millis()
                .clamp(1, 60_000) as u32,
            None => u32::MAX,
        };
        // SAFETY: Sleeps at 0% CPU until the next input message or idle-trim deadline.
        unsafe {
            MsgWaitForMultipleObjectsEx(0, null(), timeout_ms, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
        }
    }

    // SAFETY: Detaches `GWLP_USERDATA` first, then reclaims `Box<RefCell<WinHostState<A>>>`.
    unsafe {
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
        drop(Box::from_raw(raw_cell));
    }
    Ok(())
}
