//! Tooltip helpers: control-attached help text and its overlay painter.

use mako_core::{Rect, Size};
use mako_theme::ThemeSpec;

use crate::element::Button;
use crate::events::FontWeight;
use crate::paint::{PaintCmd, TextAlign};
use crate::slider::Slider;

impl<M> Button<M> {
    /// Attach help text shown on hover/focus and exposed as an accessibility description.
    pub fn tooltip(mut self, text: impl Into<String>) -> Self {
        self.tooltip = Some(text.into());
        self
    }
}

impl<M> Slider<M> {
    /// Attach help text shown while focused and exposed as an accessibility description.
    pub fn tooltip(mut self, text: impl Into<String>) -> Self {
        self.tooltip = Some(text.into());
        self
    }
}

pub(crate) fn paint_tooltip(
    cmds: &mut Vec<PaintCmd>,
    anchor: Rect,
    text: &str,
    window: Size,
    theme: &ThemeSpec,
) {
    if text.is_empty() {
        return;
    }
    let font_size = 11.0;
    let width = (text.chars().count() as f32 * font_size * 0.56 + 16.0)
        .clamp(24.0, (window.width - 8.0).max(24.0));
    let height = 22.0;
    let x =
        (anchor.x + (anchor.width - width) * 0.5).clamp(4.0, (window.width - width - 4.0).max(4.0));
    let mut y = anchor.bottom() + 6.0;
    if y + height > window.height - 4.0 {
        y = anchor.y - height - 6.0;
    }
    let y = y.clamp(4.0, (window.height - height - 4.0).max(4.0));
    let rect = Rect::new(x, y, width, height);
    cmds.push(PaintCmd::FillRoundedRect {
        rect,
        radius: 6.0,
        color: theme.palette.card_bg,
    });
    cmds.push(PaintCmd::StrokeRoundedRect {
        rect,
        radius: 6.0,
        width: 1.0,
        color: theme.palette.border_strong,
    });
    cmds.push(PaintCmd::Text {
        rect: Rect::new(x + 8.0, y, width - 16.0, height),
        text: text.to_string(),
        font_size,
        weight: FontWeight::Regular,
        color: theme.palette.text_primary,
        align: TextAlign::Center,
        fade_left: 0.0,
        fade_bg: theme.palette.card_bg,
        ellipsis: false,
        quantized_sizes: None,
    });
}
