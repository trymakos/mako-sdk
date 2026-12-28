use mako_core::{Color, Rect, Size};
use mako_glass::{GlassProfile, ToolbarGlassTokens, TrafficLightOrbKind};

use crate::events::{FontWeight, IconKind};

/// Horizontal text alignment inside a bounding rectangle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TextAlign {
    #[default]
    Left,
    Center,
    Right,
}

/// Backend-agnostic 2D paint primitive emitted by `mako-ui`.
#[derive(Debug, Clone, PartialEq)]
pub enum PaintCmd {
    WindowBodyShadow {
        body: Rect,
        radius: f32,
        body_color: Color,
        spec_top: Color,
        spec_bottom: Color,
        active: bool,
        dark: bool,
    },
    GlassPanel {
        rect: Rect,
        radius: f32,
        tint: Color,
        spec_top: Color,
        spec_bottom: Color,
        profile: GlassProfile,
        dark: bool,
    },
    ToolbarGlass {
        rect: Rect,
        radius: f32,
        tokens: ToolbarGlassTokens,
        hovered: bool,
        pressed: bool,
        disabled: bool,
    },
    TrafficLight {
        rect: Rect,
        kind: TrafficLightOrbKind,
        active_window: bool,
        show_glyph: bool,
        pressed: bool,
        disabled: bool,
        dark: bool,
    },
    FillRoundedRect {
        rect: Rect,
        radius: f32,
        color: Color,
    },
    LinearGradientRoundedRect {
        rect: Rect,
        radius: f32,
        top: Color,
        bottom: Color,
    },
    StrokeRoundedRect {
        rect: Rect,
        radius: f32,
        width: f32,
        color: Color,
    },
    OverlayScrollbar {
        viewport: Rect,
        scroll: f32,
        max_scroll: f32,
        color: Color,
    },
    Icon {
        rect: Rect,
        icon: IconKind,
        color: Color,
    },
    Text {
        rect: Rect,
        text: String,
        font_size: f32,
        weight: FontWeight,
        color: Color,
        align: TextAlign,
        fade_left: f32,
        fade_bg: Color,
        ellipsis: bool,
        quantized_sizes: Option<&'static [f32]>,
    },
    PushClip(Rect),
    PopClip,
}

impl PaintCmd {
    pub fn bounds(&self) -> Option<Rect> {
        match self {
            Self::WindowBodyShadow { body, .. } => Some(*body),
            Self::GlassPanel { rect, .. }
            | Self::ToolbarGlass { rect, .. }
            | Self::TrafficLight { rect, .. }
            | Self::FillRoundedRect { rect, .. }
            | Self::LinearGradientRoundedRect { rect, .. }
            | Self::Icon { rect, .. }
            | Self::Text { rect, .. } => Some(*rect),
            Self::OverlayScrollbar { viewport, .. } => Some(*viewport),
            Self::StrokeRoundedRect { rect, width, .. } => Some(rect.expand(*width)),
            Self::PushClip(rect) => Some(*rect),
            Self::PopClip => None,
        }
    }
}

/// Ordered draw commands for a single frame.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PaintList {
    pub size: Size,
    pub commands: Vec<PaintCmd>,
}

/// Computes minimal dirty rectangles between the previous and current `PaintList`.
///
/// Returns an empty vector when nothing changed (enabling 0% CPU idle).
pub fn compute_dirty_rects(prev: Option<&PaintList>, next: &PaintList) -> Vec<Rect> {
    let full = Rect::new(0.0, 0.0, next.size.width, next.size.height);
    let Some(prev) = prev else {
        return vec![full];
    };
    if prev.size != next.size {
        return vec![full];
    }
    if prev.commands == next.commands {
        return Vec::new();
    }

    let mut dirty = Rect::ZERO;
    let max_len = prev.commands.len().max(next.commands.len());
    for i in 0..max_len {
        let a = prev.commands.get(i);
        let b = next.commands.get(i);
        if a != b {
            if let Some(bounds) = a.and_then(PaintCmd::bounds) {
                dirty = dirty.union(bounds.expand(2.0));
            }
            if let Some(bounds) = b.and_then(PaintCmd::bounds) {
                dirty = dirty.union(bounds.expand(2.0));
            }
        }
    }

    if dirty.width <= 0.0 || dirty.height <= 0.0 {
        Vec::new()
    } else {
        let clamped_x = dirty.x.max(0.0);
        let clamped_y = dirty.y.max(0.0);
        let clamped_r = dirty.right().min(next.size.width);
        let clamped_b = dirty.bottom().min(next.size.height);
        if clamped_r <= clamped_x || clamped_b <= clamped_y {
            Vec::new()
        } else {
            vec![Rect::new(
                clamped_x,
                clamped_y,
                clamped_r - clamped_x,
                clamped_b - clamped_y,
            )]
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identical_frames_produce_zero_dirty_rects() {
        let frame = PaintList {
            size: Size::new(320.0, 480.0),
            commands: vec![PaintCmd::FillRoundedRect {
                rect: Rect::new(10.0, 10.0, 50.0, 50.0),
                radius: 8.0,
                color: Color::WHITE,
            }],
        };
        assert!(compute_dirty_rects(Some(&frame), &frame).is_empty());
    }

    #[test]
    fn single_button_change_yields_localized_dirty_rect() {
        let prev = PaintList {
            size: Size::new(400.0, 500.0),
            commands: vec![PaintCmd::FillRoundedRect {
                rect: Rect::new(20.0, 30.0, 60.0, 40.0),
                radius: 8.0,
                color: Color::BLACK,
            }],
        };
        let next = PaintList {
            size: Size::new(400.0, 500.0),
            commands: vec![PaintCmd::FillRoundedRect {
                rect: Rect::new(20.0, 30.0, 60.0, 40.0),
                radius: 8.0,
                color: Color::WHITE,
            }],
        };
        let dirty = compute_dirty_rects(Some(&prev), &next);
        assert_eq!(dirty.len(), 1);
        assert!(dirty[0].width < 100.0 && dirty[0].height < 100.0);
    }
}
