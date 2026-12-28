#![forbid(unsafe_code)]

//! Core domain primitives shared across `mako-sdk`, `mako-shell`, and Mako apps.

mod types;

pub use types::{
    Color, ColorMode, Edges, Locale, MotionPreference, Point, QualityTier, Rect, Size, ThemeId,
};
