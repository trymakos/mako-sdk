#![forbid(unsafe_code)]

//! Pure optical Liquid Glass engine and continuous G3 squircle geometry for Mako.

pub mod blur;
pub mod sdf;
pub mod surface;

use mako_core::Color;

pub use blur::PixelClip;
pub use sdf::{
    CONTINUOUS_CORNER_SPAN, continuous_corner_mix, continuous_corner_span, rounded_rect_sdf,
    sdf_continuous_rect, sdf_continuous_rect_with_grad,
};
pub use surface::{render_glass_panel, render_toolbar_glass, stroke_specular_rim};

/// Optical glass parameters controlling blur radius, bevel refraction, and specular rim intensity.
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
            blur_radius: 1.25,
            bevel_width: 14.0,
            refraction_strength: 0.90,
            rim_light_intensity: 0.85,
        }
    }
}

/// Canonical Golden Gate toolbar glass tokens (body tint, inner light line, glow, outer hairline).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ToolbarGlassTokens {
    pub tint: Color,
    pub line: Color,
    pub glow: Color,
    pub glow_depth: f32,
    pub edge: Color,
    pub edge_side: Color,
    pub dark: bool,
}

impl ToolbarGlassTokens {
    pub const fn new(dark: bool) -> Self {
        if dark {
            Self {
                tint: Color::rgba(0x48, 0x48, 0x48, 0x72),
                line: Color::rgba(0xFF, 0xFF, 0xFF, 0x38),
                glow: Color::rgba(0xFF, 0xFF, 0xFF, 0x16),
                glow_depth: 7.0,
                edge: Color::rgba(0x00, 0x00, 0x00, 0x24),
                edge_side: Color::rgba(0x00, 0x00, 0x00, 0x32),
                dark: true,
            }
        } else {
            Self {
                tint: Color::rgba(0xE3, 0xE3, 0xE3, 0x48),
                line: Color::rgba(0xFF, 0xFF, 0xFF, 0xE6),
                glow: Color::rgba(0xFF, 0xFF, 0xFF, 0x90),
                glow_depth: 6.0,
                edge: Color::rgba(0x00, 0x00, 0x00, 0x14),
                edge_side: Color::rgba(0x00, 0x00, 0x00, 0x38),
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
