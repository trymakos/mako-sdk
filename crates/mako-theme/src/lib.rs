#![forbid(unsafe_code)]

//! Structural macOS-era Theme Engine for the Mako ecosystem.

mod golden_gate;
mod macos_10;

use mako_core::{Color, ColorMode, Edges, QualityTier, ThemeId};

/// Semantic button role declared by apps; painted according to the active era.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ButtonRole {
    /// Primary accent action (e.g., `=`, `+`, `−`, `×`, `÷`, confirm).
    Primary,
    /// Secondary neutral action (e.g., digits, regular actions).
    #[default]
    Secondary,
    /// Subtle utility action (e.g., `AC`, `±`, `%`).
    Subtle,
    /// Scientific / extended keypad function action.
    Scientific,
    /// Compact chrome/toolbar trigger.
    Toolbar,
}

/// Semantic surface role for panels and containers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum SurfaceRole {
    /// Window canvas backdrop.
    #[default]
    Window,
    /// Translucent/frosted glass surface (degrades automatically with `QualityTier`).
    Glass,
    /// Recessed inset display or well (omits box when `!theme.chrome.show_display_box`).
    Inset,
    /// Floating popup / context menu surface.
    Popup,
}

/// Material rendering style resolved for the current era and `QualityTier`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MaterialStyle {
    /// Multi-stop gloss / Aqua bevel gradient (classic macOS 10).
    AquaBevel,
    /// Translucent Liquid Glass fill with crisp specular rim (Golden Gate).
    LiquidGlass,
    /// Lightweight flat/frosted fill (Lite tier or simplified surfaces).
    FlatFrosted,
}

/// Structural layout policy controlling how `WindowScaffold` arranges its slots.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChromeLayout {
    /// Window uses custom borderless squircle chrome with integrated shadow.
    pub borderless: bool,
    /// Outer corner radius of the window body in DIPs (`26.0` Golden Gate, `10.0` macOS 10).
    pub window_radius: f32,
    /// Transparent shadow margin around the window body in DIPs (`20.0`).
    pub shadow_margin: f32,
    /// Renders a dedicated classic title strip above toolbar/content (macOS 10).
    pub separate_titlebar: bool,
    /// Header/titlebar height in DIPs (`38.0` integrated Golden Gate, `28.0` classic macOS 10).
    pub titlebar_height: f32,
    /// Whether `SurfaceRole::Inset` draws a recessed box (false in Golden Gate, true in macOS 10).
    pub show_display_box: bool,
    /// Outer margin around the sidebar (floating island in Golden Gate vs. `0.0` in macOS 10).
    pub sidebar_outer_margin: Edges,
    /// Concentric corner radius applied to the sidebar container (`18.0` Golden Gate, `0.0` macOS 10).
    pub sidebar_radius: f32,
    /// Outer padding around main window content.
    pub content_padding: Edges,
    /// Default spacing between sibling controls.
    pub control_gap: f32,
}

/// Optional era-specific visual hints for apps that want subtle era fidelity.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StyleHints {
    /// Preferred corner radius for calculator/keypad buttons (`23.0` circular in Golden Gate).
    pub keypad_button_radius: f32,
    /// Preferred corner radius for standard buttons.
    pub button_radius: f32,
    /// Corner radius for floating menus and popovers.
    pub menu_radius: f32,
    /// Corner radius for inset display panels.
    pub inset_radius: f32,
    /// Whether controls draw a classic top-to-bottom glossy gradient.
    pub glossy_gradient: bool,
    /// Border stroke width for buttons and panels.
    pub border_width: f32,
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
    pub text_primary: Color,
    pub text_secondary: Color,
    pub text_on_accent: Color,
    pub border_subtle: Color,
    pub border_strong: Color,
    pub accent: Color,
    pub accent_hover: Color,
    pub accent_pressed: Color,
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
    pub chrome: ChromeLayout,
    pub hints: StyleHints,
    pub palette: Palette,
}

impl ThemeSpec {
    /// Builds the canonical `ThemeSpec` for the requested era, color mode, and quality tier.
    pub fn resolve(id: ThemeId, mode: ColorMode, quality: QualityTier) -> Self {
        match id {
            ThemeId::GoldenGate => golden_gate::build(mode, quality),
            ThemeId::MacOs10 => macos_10::build(mode, quality),
        }
    }

    /// Returns `(top_color, bottom_color, text_color)` for a button in its interaction state.
    pub fn button_colors(
        &self,
        role: ButtonRole,
        hovered: bool,
        pressed: bool,
    ) -> (Color, Color, Color) {
        let p = &self.palette;
        let (base, text) = match role {
            ButtonRole::Primary => (
                pick(p.accent, p.accent_hover, p.accent_pressed, hovered, pressed),
                p.text_on_accent,
            ),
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
        };

        if self.hints.glossy_gradient {
            let top = base.mix(Color::WHITE, if pressed { 0.04 } else { 0.24 });
            let bottom = base.mix(Color::BLACK, if pressed { 0.16 } else { 0.10 });
            (top, bottom, text)
        } else {
            (base, base, text)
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
    fn golden_gate_and_macos10_differ_structurally() {
        let gg = ThemeSpec::resolve(ThemeId::GoldenGate, ColorMode::Dark, QualityTier::High);
        let m10 = ThemeSpec::resolve(ThemeId::MacOs10, ColorMode::Light, QualityTier::High);

        assert!(!gg.chrome.separate_titlebar);
        assert!(m10.chrome.separate_titlebar);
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
    fn golden_gate_dark_matches_canonical_mako_tokens() {
        let gg = ThemeSpec::resolve(ThemeId::GoldenGate, ColorMode::Dark, QualityTier::High);
        assert_eq!(gg.palette.window_bg, Color::rgb(0x1C, 0x1C, 0x1E));
        assert_eq!(gg.palette.accent, Color::rgb(0xFF, 0x9F, 0x0A));
        assert_eq!(gg.chrome.window_radius, 26.0);
        assert_eq!(gg.chrome.shadow_margin, 20.0);
        assert_eq!(gg.chrome.sidebar_radius, 18.0);
        assert!(!gg.chrome.show_display_box);
        assert_eq!(gg.hints.keypad_button_radius, 23.0);
        let _sci = ButtonRole::Scientific;
    }

    #[test]
    fn macos10_uses_separate_titlebar_and_recessed_display() {
        let m10 = ThemeSpec::resolve(ThemeId::MacOs10, ColorMode::Light, QualityTier::High);
        assert!(m10.chrome.separate_titlebar);
        assert!(m10.chrome.show_display_box);
        assert_eq!(m10.chrome.sidebar_outer_margin, Edges::ZERO);
        assert!(m10.chrome.window_radius < 14.0);
        assert!(m10.hints.glossy_gradient);
    }
}
