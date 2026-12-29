#![forbid(unsafe_code)]

//! Core domain primitives shared across `mako-sdk`, `mako-shell`, and Mako apps.

mod capabilities;
mod motion;
mod types;

pub use capabilities::{BackdropTier, Capabilities};
pub use motion::{DampedSpring, SpringSpec, spring_step, spring_substep};
pub use types::{
    Color, ColorMode, Edges, Locale, MotionPreference, Point, QualityTier, Rect, Size, ThemeId,
    now_unix_seconds,
};
