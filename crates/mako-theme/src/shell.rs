//! Pure shell-surface style tokens for the future `mako-shell` compositor.
//!
//! These are contracts only: no current renderer reads them yet. Lengths are DIPs unless noted.

use mako_core::SpringSpec;

/// Material treatment requested for a shell surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShellSurface {
    /// Unblurred surface over the desktop.
    Clear,
    /// Frosted/solid treatment used by the classic era and by `QualityTier::Lite`.
    Frosted,
    /// Live Liquid Glass for the modern era on GPU-capable hosts.
    LiquidGlass,
}

/// Dock surface tokens.
///
/// Golden Gate geometry matches the monorepo Dock defaults (`DockTheme` / `DockPreferences`);
/// macOS 10 uses initial era tokens. The compositor will own the glass-shader parameters.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DockStyle {
    pub surface: ShellSurface,
    pub icon_size: f32,
    pub max_magnification: f32,
    pub magnification_radius: f32,
    pub icon_gap: f32,
    pub edge_gap: f32,
    pub pill_padding_x: f32,
    pub pill_padding_y: f32,
    pub indicator_radius: f32,
    pub show_indicators: bool,
}

/// Top menu-bar tokens.
///
/// `height` is the bar plate; `floating_gap` is the extra space above and below a floating bar
/// (`0` for an attached classic bar).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MenuBarStyle {
    pub surface: ShellSurface,
    pub height: f32,
    pub edge_padding: f32,
    pub floating_gap: f32,
}

/// Dropdown and context-menu tokens shared by shell menus.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MenuStyle {
    pub surface: ShellSurface,
    pub row_height: f32,
    pub text_size: f32,
    pub separator_height: f32,
    pub corner_radius: f32,
}

/// Spring profile for shell motion.
///
/// Not wired into `mako-ui` animation yet; app animations still use their own spring choices.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MotionProfile {
    pub menu_open: SpringSpec,
    pub dock_hover: SpringSpec,
    pub dock_magnification: SpringSpec,
    pub window_resize: SpringSpec,
}
