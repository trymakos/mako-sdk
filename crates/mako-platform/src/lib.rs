//! Cross-platform event-driven window host (ultra-light Win32 layered on Windows; winit on Linux).

mod idle_policy;
#[cfg(not(windows))]
mod linux_host;
#[cfg(windows)]
mod win_dib;
#[cfg(windows)]
mod win_host;
#[cfg(windows)]
mod win_keys;
#[cfg(windows)]
mod win_proc;

use mako_core::{ColorMode, Locale, QualityTier, ThemeId};
use mako_ui::MakoApp;

pub use idle_policy::{IDLE_RELEASE_DELAY, IdleMemoryPolicy, STARTUP_TRIM_DELAY};

/// Startup configuration for running a `MakoApp` natively.
#[derive(Debug, Clone, Copy)]
pub struct RunConfig {
    pub theme: ThemeId,
    pub mode: ColorMode,
    pub quality: QualityTier,
    pub locale: Locale,
}

impl Default for RunConfig {
    fn default() -> Self {
        Self {
            theme: ThemeId::GoldenGate,
            mode: ColorMode::Dark,
            quality: QualityTier::Balanced,
            locale: Locale::EnUs,
        }
    }
}

/// Runs a `MakoApp` natively (Windows 10/11 layered host or Linux Wayland/X11, 0% CPU at idle).
pub fn run_app<A: MakoApp + 'static>(app: A, config: RunConfig) -> Result<(), String> {
    #[cfg(windows)]
    {
        win_host::run_windows_app(app, config)
    }
    #[cfg(not(windows))]
    {
        linux_host::run_linux_app(app, config)
    }
}
