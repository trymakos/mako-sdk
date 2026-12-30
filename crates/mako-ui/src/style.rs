use mako_core::Edges;
use taffy::prelude::{
    AlignItems, Dimension, JustifyContent, LengthPercentage, LengthPercentageAuto,
    Rect as TaffyRect, Size as TaffySize, Style, length,
};

/// Stack layout axis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StackDir {
    #[default]
    Vertical,
    Horizontal,
}

/// Cross-axis alignment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Align {
    #[default]
    Stretch,
    Start,
    Center,
    End,
}

/// Main-axis justification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Justify {
    #[default]
    Start,
    Center,
    End,
    SpaceBetween,
}

/// Declarative layout constraints translated into `taffy::Style`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct LayoutStyle {
    pub width: Option<f32>,
    pub height: Option<f32>,
    pub min_width: Option<f32>,
    pub min_height: Option<f32>,
    pub padding: Edges,
    pub margin: Edges,
    pub gap: f32,
    pub grow: f32,
    pub align: Align,
    pub justify: Justify,
}

impl LayoutStyle {
    pub fn width(mut self, w: f32) -> Self {
        self.width = Some(w);
        self
    }

    pub fn height(mut self, h: f32) -> Self {
        self.height = Some(h);
        self
    }

    pub fn min_width(mut self, w: f32) -> Self {
        self.min_width = Some(w);
        self
    }

    pub fn min_height(mut self, h: f32) -> Self {
        self.min_height = Some(h);
        self
    }

    pub fn padding(mut self, p: Edges) -> Self {
        self.padding = p;
        self
    }

    pub fn margin(mut self, m: Edges) -> Self {
        self.margin = m;
        self
    }

    pub fn gap(mut self, g: f32) -> Self {
        self.gap = g;
        self
    }

    pub fn grow(mut self, factor: f32) -> Self {
        self.grow = factor;
        self
    }

    pub fn align(mut self, a: Align) -> Self {
        self.align = a;
        self
    }

    pub fn justify(mut self, j: Justify) -> Self {
        self.justify = j;
        self
    }
}

pub(crate) fn convert_style(s: LayoutStyle) -> Style {
    Style {
        size: TaffySize {
            width: s.width.map(length).unwrap_or(Dimension::auto()),
            height: s.height.map(length).unwrap_or(Dimension::auto()),
        },
        min_size: TaffySize {
            width: s
                .min_width
                .map(length)
                .unwrap_or(LengthPercentageAuto::auto()),
            height: s
                .min_height
                .map(length)
                .unwrap_or(LengthPercentageAuto::auto()),
        },
        padding: to_taffy_rect(s.padding),
        margin: to_taffy_margin(s.margin),
        flex_grow: s.grow,
        align_items: match s.align {
            Align::Stretch => AlignItems::STRETCH,
            Align::Start => AlignItems::FLEX_START,
            Align::Center => AlignItems::CENTER,
            Align::End => AlignItems::FLEX_END,
        },
        justify_content: match s.justify {
            Justify::Start => JustifyContent::FLEX_START,
            Justify::Center => JustifyContent::CENTER,
            Justify::End => JustifyContent::FLEX_END,
            Justify::SpaceBetween => JustifyContent::SPACE_BETWEEN,
        },
        ..Style::default()
    }
}

pub(crate) fn to_taffy_rect(e: Edges) -> TaffyRect<LengthPercentage> {
    TaffyRect {
        top: length(e.top),
        right: length(e.right),
        bottom: length(e.bottom),
        left: length(e.left),
    }
}

pub(crate) fn to_taffy_margin(e: Edges) -> TaffyRect<LengthPercentageAuto> {
    TaffyRect {
        top: length(e.top),
        right: length(e.right),
        bottom: length(e.bottom),
        left: length(e.left),
    }
}
