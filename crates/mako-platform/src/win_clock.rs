use std::ptr::null;
use std::time::{Duration, Instant};

use mako_core::MotionPreference;
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, HWND};
use windows_sys::Win32::Graphics::Gdi::{
    DEVMODEW, ENUM_CURRENT_SETTINGS, EnumDisplaySettingsW, GetMonitorInfoW,
    MONITOR_DEFAULTTONEAREST, MONITORINFOEXW, MonitorFromWindow,
};
use windows_sys::Win32::System::Threading::{
    CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, CreateWaitableTimerExW, SetWaitableTimer,
    TIMER_ALL_ACCESS,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    MWMO_INPUTAVAILABLE, MsgWaitForMultipleObjectsEx, QS_ALLINPUT, SPI_GETCLIENTAREAANIMATION,
    SystemParametersInfoW,
};

/// Absolute-deadline frame clock immune to pointer/message wakeup starvation.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct AnimClock {
    next_due: Option<Instant>,
}

impl AnimClock {
    pub(crate) fn ensure_armed(&mut self, now: Instant) {
        if self.next_due.is_none() {
            self.next_due = Some(now);
        }
    }

    pub(crate) fn clear(&mut self) {
        self.next_due = None;
    }

    pub(crate) fn is_due(&self, now: Instant) -> bool {
        self.next_due.is_some_and(|due| now >= due)
    }

    pub(crate) fn schedule_next(&mut self, now: Instant, period: Duration) {
        self.next_due = Some(now + period);
    }

    pub(crate) fn remaining(&self, now: Instant) -> Option<Duration> {
        self.next_due.map(|due| due.saturating_duration_since(now))
    }
}

/// Thread-local high-resolution waitable timer used strictly while animating or awaiting idle trim.
pub(crate) struct WaitableTimer {
    handle: HANDLE,
}

impl WaitableTimer {
    pub(crate) fn new() -> Option<Self> {
        // SAFETY: Creates an unnamed high-resolution timer owned by this struct until `Drop`.
        let handle = unsafe {
            CreateWaitableTimerExW(
                null(),
                null(),
                CREATE_WAITABLE_TIMER_HIGH_RESOLUTION,
                TIMER_ALL_ACCESS,
            )
        };
        if handle.is_null() {
            None
        } else {
            Some(Self { handle })
        }
    }

    /// Sleeps at 0% CPU until either `dur` elapses or any Win32 input/message arrives.
    pub(crate) fn wait_or_input(&self, dur: Duration) {
        let ticks_100ns = -((dur.as_nanos() / 100).max(1) as i64);
        // SAFETY: Arms our owned timer handle and waits without polling.
        unsafe {
            let _ = SetWaitableTimer(self.handle, &ticks_100ns, 0, None, null(), 0);
            let handles = [self.handle];
            MsgWaitForMultipleObjectsEx(
                1,
                handles.as_ptr(),
                u32::MAX,
                QS_ALLINPUT,
                MWMO_INPUTAVAILABLE,
            );
        }
    }
}

impl Drop for WaitableTimer {
    fn drop(&mut self) {
        if !self.handle.is_null() {
            // SAFETY: Releases our owned waitable timer handle once.
            unsafe {
                CloseHandle(self.handle);
            }
        }
    }
}

/// Queries the exact refresh period of the monitor hosting `hwnd` (60/120/144/240 Hz).
pub(crate) fn display_refresh_period(hwnd: HWND) -> Duration {
    // SAFETY: Read-only GDI monitor & display-mode query with properly initialized structs.
    let hz = unsafe {
        let hmon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        let mut info: MONITORINFOEXW = std::mem::zeroed();
        info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
        if GetMonitorInfoW(hmon, std::ptr::from_mut(&mut info.monitorInfo)) == 0 {
            return Duration::from_nanos(16_666_667);
        }
        let mut dm: DEVMODEW = std::mem::zeroed();
        dm.dmSize = size_of::<DEVMODEW>() as u16;
        if EnumDisplaySettingsW(info.szDevice.as_ptr(), ENUM_CURRENT_SETTINGS, &mut dm) == 0 {
            return Duration::from_nanos(16_666_667);
        }
        dm.dmDisplayFrequency.clamp(30, 240)
    };
    Duration::from_nanos(1_000_000_000 / u64::from(hz))
}

/// Reads Windows "Animation effects" accessibility preference (`SPI_GETCLIENTAREAANIMATION`).
pub(crate) fn system_motion_preference() -> MotionPreference {
    let mut enabled: i32 = 1;
    // SAFETY: Read-only boolean query into a local `i32`.
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            std::ptr::from_mut(&mut enabled).cast(),
            0,
        )
    };
    if ok != 0 && enabled == 0 {
        MotionPreference::Reduced
    } else {
        MotionPreference::Standard
    }
}
