#![forbid(unsafe_code)]

//! Structural macOS-era Theme Engine for the Mako ecosystem.

mod golden_gate;
mod macos_10;
mod shell;

use mako_core::{Color, ColorMode, Edges, QualityTier, ThemeId};
use mako_glass::{GlassProfile, ToolbarGlassTokens};

pub use shell::{DockStyle, MenuBarStyle, MenuStyle, MotionProfile, ShellSurface};

/// Semantic button role declared by apps; painted according to the active era.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ButtonRole {
    /// Primary accent action (e.g., `=`, `+`, `−`, `×`, `÷`, confirm).
    Primary,
    /// Secondary neutral action (e.g., digits, regular actions).
    #[default]
    Secondary,
    /// Subtle utility action (e.g., `⌫`, `AC`, `%`).
    Subtle,
    /// Scientific / extended keypad function action.
    Scientific,
    /// Compact Liquid Glass chrome/header trigger.
    Toolbar,
    /// Borderless sidebar list row (transparent at rest, smooth rounded hover/selected pill).
    ListRow,
    /// Structured readout card (e.g. Programmer `HEX`/`DEC`/`OCT`/`BIN` live base rows).
    Card,
}

/// Semantic surface role for panels and containers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum SurfaceRole {
    #[default]
    Window,
    Glass,
    Inset,
    Popup,
    Card,
}

/// Material rendering style resolved for the current era and `QualityTier`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MaterialStyle {
    AquaBevel,
    LiquidGlass,
    FlatFrosted,
}

/// Structural layout policy controlling how `WindowScaffold` arranges its slots.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChromeLayout {
    pub borderless: bool,
    pub window_radius: f32,
    pub shadow_margin: f32,
    pub separate_titlebar: bool,
    pub titlebar_height: f32,
    pub header_btn_size: f32,
    /// Golden Gate places the floating sidebar full-height (`y = 8..H-8`) and relocates traffic lights into it.
    pub sidebar_full_height: bool,
    pub show_display_box: bool,
    pub sidebar_outer_margin: Edges,
    pub sidebar_radius: f32,
    pub content_padding: Edges,
    pub control_gap: f32,
}

/// Optional era-specific visual hints for apps that want subtle era fidelity.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StyleHints {
    pub keypad_button_radius: f32,
    pub button_radius: f32,
    pub menu_radius: f32,
    pub inset_radius: f32,
    pub glossy_gradient: bool,
    pub border_width: f32,
    /// Dark Golden Gate draws zero borders on keypad keys; Light draws a subtle rim on digits only.
    pub keypad_digit_border: bool,
    pub keypad_all_borders: bool,
}

/// Color palette resolved for an era + `ColorMode` + `QualityTier`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Palette {
    pub window_bg: Color,
    pub spec_top: Color,
    pub spec_bottom: Color,
    pub titlebar_top: Color,
    pub titlebar_bottom: Color,
    pub sidebar_bg: Color,
    pub inset_bg: Color,
    pub popup_bg: Color,
    pub card_bg: Color,
    pub card_rim: Color,
    pub divider: Color,
    pub row_hover: Color,
    pub row_selected: Color,
    pub text_primary: Color,
    pub text_secondary: Color,
    pub text_disabled: Color,
    pub text_on_accent: Color,
    pub border_subtle: Color,
    pub border_strong: Color,
    pub accent: Color,
    pub accent_hover: Color,
    pub accent_pressed: Color,
    pub accent_unfocused: Color,
    pub op_selected_bg: Color,
    pub op_selected_fg: Color,
    pub secondary_bg: Color,
    pub secondary_hover: Color,
    pub secondary_pressed: Color,
    pub subtle_bg: Color,
    pub subtle_hover: Color,
    pub subtle_pressed: Color,
    pub sci_bg: Color,
    pub sci_hover: Color,
    pub sci_pressed: Color,
    pub toolbar_bg: Color,
    pub toolbar_hover: Color,
    pub toolbar_pressed: Color,
    pub menu_hover_bg: Color,
    pub menu_hover_text: Color,
    pub destructive: Color,
    pub traffic_close: Color,
    pub traffic_minimize: Color,
    pub traffic_zoom: Color,
    pub traffic_inactive: Color,
}

/// Complete theme specification consumed by `mako-ui`, renderers, and Shell surfaces.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThemeSpec {
    pub id: ThemeId,
    pub mode: ColorMode,
    pub quality: QualityTier,
    pub material: MaterialStyle,
    pub glass: GlassProfile,
    pub toolbar_glass: ToolbarGlassTokens,
    pub chrome: ChromeLayout,
    pub hints: StyleHints,
    pub dock: DockStyle,
    pub menu_bar: MenuBarStyle,
    pub menu: MenuStyle,
    pub motion: MotionProfile,
    pub palette: Palette,
}

impl ThemeSpec {
    pub fn resolve(id: ThemeId, mode: ColorMode, quality: QualityTier) -> Self {
        match id {
            ThemeId::GoldenGate => golden_gate::build(mode, quality),
            ThemeId::MacOs10 => macos_10::build(mode, quality),
        }
    }

    /// Returns `(top_color, bottom_color, text_color, draw_border)` for a button state.
    #[allow(clippy::too_many_arguments)]
    pub fn button_appearance(
        &self,
        role: ButtonRole,
        hovered: bool,
        pressed: bool,
        selected: bool,
        disabled: bool,
        active_window: bool,
        keypad_style: bool,
    ) -> (Color, Color, Color, bool) {
        let p = &self.palette;
        if disabled {
            let bg = match role {
                ButtonRole::ListRow => Color::TRANSPARENT,
                ButtonRole::Card => p.card_bg,
                ButtonRole::Toolbar => p.toolbar_bg.with_alpha(110),
                _ => p.window_bg.mix(p.sci_bg, 0.45),
            };
            return (bg, bg, p.text_disabled, false);
        }

        if role == ButtonRole::ListRow {
            let bg = if selected || pressed {
                p.row_selected
            } else if hovered {
                p.row_hover
            } else {
                Color::TRANSPARENT
            };
            return (bg, bg, p.text_primary, false);
        }

        if role == ButtonRole::Card {
            let bg = if selected {
                p.card_bg.mix(
                    p.accent,
                    if self.mode == ColorMode::Dark {
                        0.16
                    } else {
                        0.11
                    },
                )
            } else if pressed {
                p.card_bg.mix(p.text_primary, 0.12)
            } else if hovered {
                p.card_bg.mix(p.text_primary, 0.06)
            } else {
                p.card_bg
            };
            let fg = if selected {
                p.text_primary
            } else {
                p.text_secondary
            };
            return (bg, bg, fg, true);
        }

        let (base, text) = match role {
            ButtonRole::Primary => {
                if selected {
                    (p.op_selected_bg, p.op_selected_fg)
                } else if !active_window {
                    (p.accent_unfocused, p.text_on_accent)
                } else {
                    (
                        pick(p.accent, p.accent_hover, p.accent_pressed, hovered, pressed),
                        p.text_on_accent,
                    )
                }
            }
            ButtonRole::Secondary => (
                pick(
                    p.secondary_bg,
                    p.secondary_hover,
                    p.secondary_pressed,
                    hovered,
                    pressed,
                ),
                p.text_primary,
            ),
            ButtonRole::Subtle => (
                pick(
                    p.subtle_bg,
                    p.subtle_hover,
                    p.subtle_pressed,
                    hovered,
                    pressed,
                ),
                p.text_primary,
            ),
            ButtonRole::Scientific => (
                pick(p.sci_bg, p.sci_hover, p.sci_pressed, hovered, pressed),
                p.text_primary,
            ),
            ButtonRole::Toolbar => (
                pick(
                    p.toolbar_bg,
                    p.toolbar_hover,
                    p.toolbar_pressed,
                    hovered,
                    pressed,
                ),
                p.text_primary,
            ),
            ButtonRole::ListRow | ButtonRole::Card => unreachable!(),
        };

        let draw_border = if keypad_style {
            self.hints.keypad_all_borders
                || (self.hints.keypad_digit_border && role == ButtonRole::Secondary)
        } else {
            role != ButtonRole::Primary
        };

        if self.hints.glossy_gradient {
            let top = base.mix(Color::WHITE, if pressed { 0.04 } else { 0.24 });
            let bottom = base.mix(Color::BLACK, if pressed { 0.16 } else { 0.10 });
            (top, bottom, text, draw_border)
        } else {
            (base, base, text, draw_border)
        }
    }
}

const fn pick(
    rest: Color,
    hover: Color,
    pressed: Color,
    is_hover: bool,
    is_pressed: bool,
) -> Color {
    if is_pressed {
        pressed
    } else if is_hover {
        hover
    } else {
        rest
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shell_style_contracts_are_era_specific() {
        let gg = ThemeSpec::resolve(ThemeId::GoldenGate, ColorMode::Dark, QualityTier::High);
        let m10 = ThemeSpec::resolve(ThemeId::MacOs10, ColorMode::Light, QualityTier::High);

        assert_eq!(gg.dock.surface, ShellSurface::LiquidGlass);
        assert_eq!(m10.dock.surface, ShellSurface::Frosted);
        assert_eq!(gg.menu_bar.surface, ShellSurface::LiquidGlass);
        assert_eq!(m10.menu_bar.surface, ShellSurface::Frosted);
        assert_eq!(gg.menu_bar.floating_gap, 4.0);
        assert_eq!(m10.menu_bar.floating_gap, 0.0);
        assert_eq!(gg.menu.corner_radius, 14.0);
        assert_eq!(m10.menu.corner_radius, 6.0);
        assert_ne!(gg.motion.menu_open, m10.motion.menu_open);
    }

    #[test]
    fn lite_shell_surfaces_drop_live_glass_but_keep_tokens() {
        let high = ThemeSpec::resolve(ThemeId::GoldenGate, ColorMode::Dark, QualityTier::High);
        let lite = ThemeSpec::resolve(ThemeId::GoldenGate, ColorMode::Dark, QualityTier::Lite);

        assert_eq!(high.dock.surface, ShellSurface::LiquidGlass);
        assert_eq!(lite.dock.surface, ShellSurface::Frosted);
        assert_eq!(lite.menu_bar.surface, ShellSurface::Frosted);
        assert_eq!(lite.menu.surface, ShellSurface::Frosted);
        assert_eq!(lite.dock.icon_size, high.dock.icon_size);
    }

    #[test]
    fn shell_metrics_follow_the_monorepo_defaults() {
        let gg = ThemeSpec::resolve(ThemeId::GoldenGate, ColorMode::Dark, QualityTier::High);

        assert_eq!(gg.dock.icon_size, 48.0);
        assert_eq!(gg.dock.max_magnification, 1.75);
        assert_eq!(gg.dock.magnification_radius, 168.0);
        assert_eq!(gg.dock.icon_gap, 6.5);
        assert_eq!(gg.dock.edge_gap, 8.0);
        assert_eq!(gg.dock.pill_padding_x, 15.0);
        assert_eq!(gg.dock.pill_padding_y, 6.5);
        assert_eq!(gg.dock.indicator_radius, 2.0);
        assert!(gg.dock.show_indicators);
        assert_eq!(gg.menu_bar.height, 28.0);
        assert_eq!(gg.menu_bar.edge_padding, 10.0);
        assert_eq!(gg.menu.row_height, 24.0);
        assert_eq!(gg.menu.text_size, 13.0);
        assert_eq!(gg.menu.separator_height, 11.0);
    }

    #[test]
    fn golden_gate_and_macos10_differ_structurally() {
        let gg = ThemeSpec::resolve(ThemeId::GoldenGate, ColorMode::Dark, QualityTier::High);
        let m10 = ThemeSpec::resolve(ThemeId::MacOs10, ColorMode::Light, QualityTier::High);

        assert!(!gg.chrome.separate_titlebar);
        assert!(gg.chrome.sidebar_full_height);
        assert!(m10.chrome.separate_titlebar);
        assert!(!m10.chrome.sidebar_full_height);
        assert!(gg.chrome.sidebar_outer_margin.left > 0.0);
        assert_eq!(m10.chrome.sidebar_outer_margin.left, 0.0);
        assert!(gg.hints.keypad_button_radius > m10.hints.keypad_button_radius);
        assert!(!gg.hints.glossy_gradient);
        assert!(m10.hints.glossy_gradient);
    }

    #[test]
    fn lite_tier_degrades_liquid_glass_material() {
        let high = ThemeSpec::resolve(ThemeId::GoldenGate, ColorMode::Dark, QualityTier::High);
        let lite = ThemeSpec::resolve(ThemeId::GoldenGate, ColorMode::Dark, QualityTier::Lite);
        assert_eq!(high.material, MaterialStyle::LiquidGlass);
        assert_eq!(lite.material, MaterialStyle::FlatFrosted);
    }

    #[test]
    fn golden_gate_dark_has_zero_borders_on_keypad_and_list_rows() {
        let gg = ThemeSpec::resolve(ThemeId::GoldenGate, ColorMode::Dark, QualityTier::High);
        assert_eq!(gg.palette.window_bg, Color::rgb(0x1C, 0x1C, 0x1E));
        assert!(
            !gg.button_appearance(
                ButtonRole::Secondary,
                false,
                false,
                false,
                false,
                true,
                true
            )
            .3
        );
        let (rest_bg, _, _, border) =
            gg.button_appearance(ButtonRole::ListRow, false, false, false, false, true, false);
        assert_eq!(rest_bg, Color::TRANSPARENT);
        assert!(!border);
        let (sel_bg, _, _, _) =
            gg.button_appearance(ButtonRole::ListRow, false, false, true, false, true, false);
        assert!(sel_bg.a > 0);
    }

    #[test]
    fn macos10_uses_separate_titlebar_and_recessed_display() {
        let m10 = ThemeSpec::resolve(ThemeId::MacOs10, ColorMode::Light, QualityTier::High);
        assert!(m10.chrome.separate_titlebar);
        assert!(m10.chrome.show_display_box);
        assert_eq!(m10.chrome.sidebar_outer_margin, Edges::ZERO);
        assert!(m10.hints.glossy_gradient);
        assert!(
            m10.button_appearance(
                ButtonRole::Secondary,
                false,
                false,
                false,
                false,
                true,
                true
            )
            .3
        );
    }
}
