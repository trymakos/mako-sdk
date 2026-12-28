use std::ptr::{null, null_mut};
use std::time::Instant;

use mako_core::{Point, Rect, Size};
use mako_render_cpu::CpuRenderer;
use mako_ui::{Command, MakoApp, UiSession};
use windows_sys::Win32::Foundation::{HWND, POINT, RECT, SIZE};
use windows_sys::Win32::Graphics::Gdi::{AC_SRC_ALPHA, AC_SRC_OVER, BLENDFUNCTION};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, DispatchMessageW, GWLP_USERDATA, GetWindowRect, IDC_ARROW,
    LoadCursorW, MSG, MWMO_INPUTAVAILABLE, MsgWaitForMultipleObjectsEx, PM_REMOVE, PeekMessageW,
    QS_ALLINPUT, RegisterClassExW, SPI_GETWORKAREA, SW_MINIMIZE, SW_SHOW, SetWindowDisplayAffinity,
    SetWindowLongPtrW, ShowWindow, SystemParametersInfoW, TranslateMessage, ULW_ALPHA,
    UPDATELAYEREDWINDOWINFO, UpdateLayeredWindowIndirect, WDA_NONE, WM_QUIT, WNDCLASSEXW,
    WS_EX_APPWINDOW, WS_EX_LAYERED, WS_MINIMIZEBOX, WS_POPUP, WS_SYSMENU,
};

use crate::RunConfig;
use crate::idle_policy::IdleMemoryPolicy;
use crate::win_dib::{
    DibSurface, clear_window_region, enable_per_monitor_v2, read_clipboard_text, settle_memory,
    write_clipboard_text,
};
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

    fn execute_commands(&mut self) {
        for cmd in self.session.take_commands() {
            match cmd {
                Command::SetClipboard(text) => write_clipboard_text(&text),
                Command::RequestPaste => {
                    if let Some(text) = read_clipboard_text()
                        && self.session.handle_paste(text)
                    {
                        self.needs_present = true;
                    }
                }
                Command::Minimize => {
                    // SAFETY: Minimizes our own top-level HWND.
                    unsafe {
                        ShowWindow(self.hwnd, SW_MINIMIZE);
                    }
                }
                Command::Quit => {
                    self.should_quit = true;
                    // SAFETY: Destroys our own top-level HWND cleanly.
                    unsafe {
                        DestroyWindow(self.hwnd);
                    }
                }
                Command::SetTheme(_) | Command::SetColorMode(_) | Command::SetQuality(_) => {}
            }
        }
    }

    fn present_if_needed(&mut self) {
        if !self.needs_present || self.policy.is_minimized() || self.should_quit {
            return;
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
            clear_window_region(self.hwnd);
        }

        let dirty_frame_rects: Vec<Rect> = if resized {
            vec![Rect::new(
                0.0,
                0.0,
                total_w as f32 / self.scale,
                total_h as f32 / self.scale,
            )]
        } else if frame.dirty_rects.is_empty() {
            return;
        } else {
            frame
                .dirty_rects
                .iter()
                .map(|r| Rect::new(r.x + m, r.y + m, r.width, r.height))
                .collect()
        };

        let Some(dib) = self.dib.as_mut() else {
            return;
        };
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
        // SAFETY: Reads current top-left screen coordinates of our own HWND.
        unsafe {
            GetWindowRect(self.hwnd, &mut win_rc);
        }
        let dst_pt = POINT {
            x: win_rc.left,
            y: win_rc.top,
        };
        let src_pt = POINT { x: 0, y: 0 };
        let size = SIZE {
            cx: total_w as i32,
            cy: total_h as i32,
        };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        let info = UPDATELAYEREDWINDOWINFO {
            cbSize: size_of::<UPDATELAYEREDWINDOWINFO>() as u32,
            hdcDst: null_mut(),
            pptDst: &dst_pt,
            psize: &size,
            hdcSrc: dib.mem_dc(),
            pptSrc: &src_pt,
            crKey: 0,
            pblend: &blend,
            dwFlags: ULW_ALPHA,
            prcDirty: if resized { null() } else { &dirty_rc },
        };
        // SAFETY: Presents our premultiplied BGRA DIB to our layered HWND.
        unsafe {
            UpdateLayeredWindowIndirect(self.hwnd, &info);
        }
        self.policy.mark_frame_presented(Instant::now());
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

pub(crate) fn run_windows_app<A: MakoApp + 'static>(
    app: A,
    config: RunConfig,
) -> Result<(), String> {
    enable_per_monitor_v2();
    let class_name: Vec<u16> = "MakoLayeredWindowV2\0".encode_utf16().collect();
    let session = UiSession::new(
        app,
        config.theme,
        config.mode,
        config.quality,
        config.locale,
    );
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

        let mut work = RECT {
            left: 0,
            top: 0,
            right: 1280,
            bottom: 720,
        };
        SystemParametersInfoW(SPI_GETWORKAREA, 0, std::ptr::from_mut(&mut work).cast(), 0);
        let init_body = session.window_size();
        let m = session.theme().chrome.shadow_margin;
        let w = (init_body.width + m * 2.0).round() as i32;
        let h = (init_body.height + m * 2.0).round() as i32;
        let x = work.left + ((work.right - work.left) - w) / 2;
        let y = work.top + ((work.bottom - work.top) - h) / 2;

        CreateWindowExW(
            WS_EX_LAYERED | WS_EX_APPWINDOW,
            class_name.as_ptr(),
            title.as_ptr(),
            WS_POPUP | WS_MINIMIZEBOX | WS_SYSMENU,
            x,
            y,
            w,
            h,
            null_mut(),
            null_mut(),
            hinstance,
            null(),
        )
    };
    if hwnd.is_null() {
        return Err("CreateWindowExW failed".into());
    }

    // SAFETY: Enforces `WDA_NONE` and queries per-monitor DPI.
    let scale = unsafe {
        SetWindowDisplayAffinity(hwnd, WDA_NONE);
        let dpi = GetDpiForWindow(hwnd);
        if dpi > 0 { dpi as f32 / 96.0 } else { 1.0 }
    };

    let mut state = Box::new(WinHostState {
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
    });
    let state_ptr = std::ptr::from_mut(state.as_mut()) as isize;
    // SAFETY: Attaches `state_ptr` for the duration of the loop below; cleared before drop.
    unsafe {
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, state_ptr);
        ShowWindow(hwnd, SW_SHOW);
    }

    state.present_if_needed();

    let mut msg: MSG = unsafe { std::mem::zeroed() };
    loop {
        // SAFETY: Standard Win32 message drain followed by zero-CPU idle sleep.
        unsafe {
            while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                if msg.message == WM_QUIT {
                    SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                    return Ok(());
                }
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        state.execute_commands();
        state.present_if_needed();
        state.run_idle_housekeeping();
        if state.should_quit {
            break;
        }

        let timeout_ms = match state.policy.next_deadline() {
            Some(deadline) => deadline
                .saturating_duration_since(Instant::now())
                .as_millis()
                .min(60_000) as u32,
            None => u32::MAX,
        };
        // SAFETY: Sleeps at 0% CPU until the next input message or idle-trim deadline.
        unsafe {
            MsgWaitForMultipleObjectsEx(0, null(), timeout_ms, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
        }
    }

    // SAFETY: Clears GWLP_USERDATA before `state` drops.
    unsafe {
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
    }
    Ok(())
}
