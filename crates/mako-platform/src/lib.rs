//! Cross-platform event-driven window host (ultra-light Win32 layered on Windows; winit on Linux).

mod a11y_tree;
mod idle_policy;
#[cfg(not(windows))]
mod linux_a11y;
#[cfg(not(windows))]
mod linux_host;
pub mod linux_support;
#[cfg(windows)]
mod win_a11y;
#[cfg(windows)]
mod win_clock;
#[cfg(windows)]
mod win_dialogs;
#[cfg(windows)]
mod win_dib;
#[cfg(windows)]
mod win_host;
#[cfg(windows)]
mod win_ime;
#[cfg(windows)]
mod win_keys;
#[cfg(windows)]
mod win_popup;
#[cfg(windows)]
mod win_present;
#[cfg(windows)]
mod win_proc;
#[cfg(windows)]
mod win_resize;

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

impl RunConfig {
    /// Returns a startup config using the host OS's preferred UI language (`pt-*` -> `PtBr`).
    pub fn for_system() -> Self {
        Self {
            locale: detect_system_locale(),
            ..Self::default()
        }
    }
}

fn detect_system_locale() -> Locale {
    #[cfg(windows)]
    {
        // SAFETY: Pure read-only query of current user's UI language identifier.
        let lang_id = unsafe { windows_sys::Win32::Globalization::GetUserDefaultUILanguage() };
        // Primary language ID 0x16 is LANG_PORTUGUESE.
        if (lang_id & 0x03FF) == 0x16 {
            return Locale::PtBr;
        }
        Locale::EnUs
    }
    #[cfg(not(windows))]
    {
        for var in ["LC_ALL", "LC_MESSAGES", "LANG"] {
            if let Ok(val) = std::env::var(var)
                && val.to_ascii_lowercase().starts_with("pt")
            {
                return Locale::PtBr;
            }
        }
        Locale::EnUs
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
