use std::ffi::c_void;
use std::ptr::null_mut;

use windows_sys::Win32::Foundation::{GlobalFree, HANDLE, HWND, POINT, RECT, SIZE};
use windows_sys::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION,
    CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC,
    GetMonitorInfoW, GetWindowRgnBox, HBITMAP, HDC, HGDIOBJ, MONITOR_DEFAULTTONEAREST, MONITORINFO,
    MonitorFromWindow, ReleaseDC, SelectObject, SetWindowRgn,
};
use windows_sys::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, SetClipboardData,
};
use windows_sys::Win32::System::Memory::{
    GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock, HeapOptimizeResources, HeapSetInformation,
};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, SetProcessWorkingSetSize};
use windows_sys::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    SWP_NOACTIVATE, SWP_NOZORDER, SetWindowPos, ULW_ALPHA, UPDATELAYEREDWINDOWINFO,
    UpdateLayeredWindowIndirect,
};

const CF_UNICODETEXT: u32 = 13;

#[repr(C)]
struct HeapOptimizeResourcesInfo {
    version: u32,
    flags: u32,
}

/// RAII 32-bit top-down premultiplied BGRA `DIBSection` + memory `HDC` (zero duplicate buffers).
pub(crate) struct DibSurface {
    mem_dc: HDC,
    bitmap: HBITMAP,
    old_obj: HGDIOBJ,
    bits: *mut u32,
    width: u32,
    height: u32,
}

impl DibSurface {
    pub(crate) fn new(width: u32, height: u32) -> Result<Self, String> {
        let w = width.max(1);
        let h = height.max(1);
        // SAFETY: Creates a screen-compatible memory DC owned by this struct until `Drop`.
        let mem_dc = unsafe { CreateCompatibleDC(null_mut()) };
        if mem_dc.is_null() {
            return Err("CreateCompatibleDC returned null".into());
        }
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w as i32,
                biHeight: -(h as i32),
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..unsafe { std::mem::zeroed() }
            },
            ..unsafe { std::mem::zeroed() }
        };
        let mut raw_bits: *mut c_void = null_mut();
        // SAFETY: Allocates a 32-bit top-down BGRA DIB owned until `Drop`.
        let bitmap =
            unsafe { CreateDIBSection(mem_dc, &bmi, DIB_RGB_COLORS, &mut raw_bits, null_mut(), 0) };
        if bitmap.is_null() || raw_bits.is_null() {
            // SAFETY: Cleans up partially allocated GDI handles on failure.
            unsafe {
                if !bitmap.is_null() {
                    DeleteObject(bitmap);
                }
                DeleteDC(mem_dc);
            }
            return Err("CreateDIBSection failed".into());
        }
        // SAFETY: Selects our bitmap into `mem_dc`; previous object is restored on `Drop`.
        let old_obj = unsafe { SelectObject(mem_dc, bitmap) };
        Ok(Self {
            mem_dc,
            bitmap,
            old_obj,
            bits: raw_bits.cast::<u32>(),
            width: w,
            height: h,
        })
    }

    #[inline]
    pub(crate) fn width(&self) -> u32 {
        self.width
    }

    #[inline]
    pub(crate) fn height(&self) -> u32 {
        self.height
    }

    #[inline]
    pub(crate) fn mem_dc(&self) -> HDC {
        self.mem_dc
    }

    #[inline]
    pub(crate) fn pixels_mut(&mut self) -> &mut [u32] {
        let len = (self.width as usize) * (self.height as usize);
        // SAFETY: `self.bits` points to `width * height` valid `u32` pixels for the DIB lifetime.
        unsafe { std::slice::from_raw_parts_mut(self.bits, len) }
    }
}

impl Drop for DibSurface {
    fn drop(&mut self) {
        // SAFETY: Restores the original GDI object and releases the DIB bitmap and memory DC.
        unsafe {
            SelectObject(self.mem_dc, self.old_obj);
            DeleteObject(self.bitmap);
            DeleteDC(self.mem_dc);
        }
    }
}

pub(crate) fn enable_per_monitor_v2() {
    // SAFETY: Process-wide DPI awareness setup invoked once before window creation.
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
}

/// Removes any OS-attached GDI window region that could clip expanded layered surfaces.
pub(crate) fn clear_window_region(hwnd: HWND) {
    let mut rc = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    // SAFETY: Queries and clears any GDI HRGN on our own top-level layered window.
    unsafe {
        if GetWindowRgnBox(hwnd, &mut rc) != 0 {
            SetWindowRgn(hwnd, null_mut(), 0);
        }
    }
}

/// Presents a premultiplied BGRA DIB onto a layered Win32 HWND via `UpdateLayeredWindowIndirect`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn present_layered_surface(
    hwnd: HWND,
    mem_dc: HDC,
    dst_x: i32,
    dst_y: i32,
    width: i32,
    height: i32,
    dirty_rc: Option<&RECT>,
    fallback_resize: bool,
) {
    let dst_pt = POINT { x: dst_x, y: dst_y };
    let src_pt = POINT { x: 0, y: 0 };
    let size = SIZE {
        cx: width,
        cy: height,
    };
    let blend = BLENDFUNCTION {
        BlendOp: AC_SRC_OVER as u8,
        BlendFlags: 0,
        SourceConstantAlpha: 255,
        AlphaFormat: AC_SRC_ALPHA as u8,
    };
    // SAFETY: Passes screen DC to `UpdateLayeredWindowIndirect` and releases it immediately.
    unsafe {
        let screen_dc = GetDC(null_mut());
        let info = UPDATELAYEREDWINDOWINFO {
            cbSize: size_of::<UPDATELAYEREDWINDOWINFO>() as u32,
            hdcDst: screen_dc,
            pptDst: &dst_pt,
            psize: &size,
            hdcSrc: mem_dc,
            pptSrc: &src_pt,
            crKey: 0,
            pblend: &blend,
            dwFlags: ULW_ALPHA,
            prcDirty: dirty_rc.map_or(std::ptr::null(), std::ptr::from_ref),
        };
        let ok = UpdateLayeredWindowIndirect(hwnd, &info);
        if ok == 0 && fallback_resize {
            SetWindowPos(
                hwnd,
                null_mut(),
                dst_x,
                dst_y,
                width,
                height,
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
            clear_window_region(hwnd);
            UpdateLayeredWindowIndirect(hwnd, &info);
        }
        if !screen_dc.is_null() {
            ReleaseDC(null_mut(), screen_dc);
        }
    }
}

/// Clamps a window's `(x, y)` so its frame fits inside the nearest monitor's work area.
pub(crate) fn clamp_to_work_area(hwnd: HWND, x: i32, y: i32, w: i32, h: i32) -> (i32, i32) {
    // SAFETY: Queries work-area bounds of the monitor hosting `hwnd`.
    unsafe {
        let hmon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        if hmon.is_null() {
            return (x, y);
        }
        let mut info: MONITORINFO = std::mem::zeroed();
        info.cbSize = size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(hmon, &mut info) == 0 {
            return (x, y);
        }
        let wa = info.rcWork;
        let max_x = (wa.right - w).max(wa.left);
        let max_y = (wa.bottom - h).max(wa.top);
        (x.clamp(wa.left, max_x), y.clamp(wa.top, max_y))
    }
}

/// Returns freed heap pages and trims the process working set to minimize idle RAM (< 1–2 MB).
pub(crate) fn settle_memory() {
    let info = HeapOptimizeResourcesInfo {
        version: 1,
        flags: 0,
    };
    // SAFETY: Documented process-wide heap resource optimization and working-set trim.
    unsafe {
        HeapSetInformation(
            null_mut(),
            HeapOptimizeResources,
            std::ptr::from_ref(&info).cast(),
            size_of::<HeapOptimizeResourcesInfo>(),
        );
        SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
    }
}

pub(crate) fn write_clipboard_text(text: &str) {
    let utf16: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    let bytes = utf16.len() * size_of::<u16>();
    // SAFETY: Standard Win32 CF_UNICODETEXT clipboard transfer with proper unlock/close.
    unsafe {
        if OpenClipboard(null_mut()) == 0 {
            return;
        }
        EmptyClipboard();
        let hmem = GlobalAlloc(GMEM_MOVEABLE, bytes);
        if !hmem.is_null() {
            let dst = GlobalLock(hmem).cast::<u16>();
            if !dst.is_null() {
                std::ptr::copy_nonoverlapping(utf16.as_ptr(), dst, utf16.len());
                GlobalUnlock(hmem);
                if SetClipboardData(CF_UNICODETEXT, hmem as HANDLE).is_null() {
                    GlobalFree(hmem);
                }
            } else {
                GlobalFree(hmem);
            }
        }
        CloseClipboard();
    }
}

pub(crate) fn read_clipboard_text() -> Option<String> {
    // SAFETY: Standard Win32 CF_UNICODETEXT clipboard read; locks and unlocks within OpenClipboard.
    unsafe {
        if OpenClipboard(null_mut()) == 0 {
            return None;
        }
        let result = (|| {
            let hmem = GetClipboardData(CF_UNICODETEXT);
            if hmem.is_null() {
                return None;
            }
            let ptr = GlobalLock(hmem).cast::<u16>();
            if ptr.is_null() {
                return None;
            }
            let mut len = 0usize;
            while *ptr.add(len) != 0 && len < 4096 {
                len += 1;
            }
            let slice = std::slice::from_raw_parts(ptr, len);
            let out = String::from_utf16_lossy(slice);
            GlobalUnlock(hmem);
            Some(out)
        })();
        CloseClipboard();
        result
    }
}
