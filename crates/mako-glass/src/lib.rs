#![forbid(unsafe_code)]

//! Pure optical Liquid Glass engine, continuous G3 squircle geometry, and 3D glass traffic lights.

pub mod blur;
pub mod sdf;
pub mod surface;
pub mod traffic_light;

use mako_core::Color;

pub use blur::PixelClip;
pub use sdf::{
    CONTINUOUS_CORNER_SPAN, continuous_corner_mix, continuous_corner_span, rounded_rect_sdf,
    sdf_continuous_rect, sdf_continuous_rect_with_grad,
};
pub use surface::{
    draw_rounded_shadow, render_glass_panel, render_toolbar_glass, stroke_specular_rim,
};
pub use traffic_light::{TrafficLightOrbKind, TrafficLightSpec, draw_liquid_glass_orb};

/// Optical glass parameters calibrated to Mako's Golden Gate `GlassProfile::default()`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GlassProfile {
    pub blur_radius: f32,
    pub bevel_width: f32,
    pub refraction_strength: f32,
    pub rim_light_intensity: f32,
}

impl Default for GlassProfile {
    fn default() -> Self {
        Self {
            blur_radius: 1.2,
            bevel_width: 24.0,
            refraction_strength: 1.0,
            rim_light_intensity: 1.0,
        }
    }
}

/// Canonical Golden Gate elevated glass toolbar button tokens (matched to Mako's `ThemeTokens`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ToolbarGlassTokens {
    pub fill: Color,
    pub hover: Color,
    pub pressed: Color,
    pub rim_top: Color,
    pub rim_bottom: Color,
    pub shadow: Color,
    pub dark: bool,
}

impl ToolbarGlassTokens {
    pub const fn new(dark: bool) -> Self {
        if dark {
            Self {
                fill: Color::rgb(0x41, 0x41, 0x45),
                hover: Color::rgb(0x4C, 0x4C, 0x50),
                pressed: Color::rgb(0x58, 0x58, 0x5D),
                rim_top: Color::rgba(0xFF, 0xFF, 0xFF, 0x28),
                rim_bottom: Color::rgba(0x00, 0x00, 0x00, 0x18),
                shadow: Color::rgba(0x00, 0x00, 0x00, 0x40),
                dark: true,
            }
        } else {
            Self {
                fill: Color::rgb(0xFF, 0xFF, 0xFF),
                hover: Color::rgb(0xF0, 0xF0, 0xF3),
                pressed: Color::rgb(0xE2, 0xE2, 0xE7),
                rim_top: Color::rgba(0x00, 0x00, 0x00, 0x14),
                rim_bottom: Color::rgba(0x00, 0x00, 0x00, 0x1A),
                shadow: Color::rgba(0x00, 0x00, 0x00, 0x26),
                dark: false,
            }
        }
    }
}

/// Reusable scratch buffers for zero-allocation-per-frame glass shading; drops to 0 B at idle.
#[derive(Default)]
pub struct GlassScratch {
    pub(crate) planes: Vec<[f32; 4]>,
    pub(crate) temp: Vec<[f32; 4]>,
    pub(crate) sums: Vec<[f32; 4]>,
}

impl GlassScratch {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn allocated_elements(&self) -> usize {
        self.planes.capacity() + self.temp.capacity() + self.sums.capacity()
    }

    /// Drops all temporary blur buffers back to 0 bytes when entering idle.
    pub fn release_idle(&mut self) {
        self.planes.clear();
        self.planes.shrink_to_fit();
        self.temp.clear();
        self.temp.shrink_to_fit();
        self.sums.clear();
        self.sums.shrink_to_fit();
    }
}
