//! First-class toggle switch built on the semantic button press/focus pipeline.

use mako_core::Rect;
use mako_theme::ThemeSpec;

use crate::element::{Button, Element, LayoutStyle};
use crate::paint::PaintCmd;

impl<M> Element<M> {
    /// A semantic toggle switch: role `Switch` in accessibility, toggled state in UIA.
    pub fn switch(
        id: impl Into<String>,
        label: impl Into<String>,
        on: bool,
        on_toggle: M,
    ) -> Button<M> {
        let mut button = Element::button(id, label, on_toggle);
        button.toggle = Some(on);
        button.style = LayoutStyle::default().width(48.0).height(28.0);
        button
    }
}

pub(crate) fn paint_switch(
    cmds: &mut Vec<PaintCmd>,
    rect: Rect,
    on: bool,
    focused: bool,
    hovered: bool,
    pressed: bool,
    theme: &ThemeSpec,
) {
    let palette = &theme.palette;
    let track_w = 42.0_f32.min(rect.width - 6.0).max(32.0);
    let track_h = 24.0_f32.min(rect.height - 4.0).max(20.0);
    let track = Rect::new(
        rect.x + ((rect.width - track_w) * 0.5).max(0.0),
        rect.y + ((rect.height - track_h) * 0.5).max(0.0),
        track_w,
        track_h,
    );
    let track_color = if on {
        if pressed {
            palette.accent_pressed
        } else if hovered {
            palette.accent_hover
        } else {
            palette.accent
        }
    } else if pressed {
        palette.subtle_pressed
    } else if hovered {
        palette.subtle_hover
    } else {
        palette.subtle_bg
    };
    cmds.push(PaintCmd::FillRoundedRect {
        rect: track,
        radius: track_h * 0.5,
        color: track_color,
    });
    if focused {
        cmds.push(PaintCmd::StrokeRoundedRect {
            rect: track.expand(2.0),
            radius: track_h * 0.5 + 2.0,
            width: 2.0,
            color: palette.accent,
        });
    }
    let knob = 18.0_f32.min(track_h - 4.0);
    let inset = 3.0;
    let knob_x = if on {
        track.right() - inset - knob
    } else {
        track.x + inset
    };
    let knob_rect = Rect::new(knob_x, track.y + (track.height - knob) * 0.5, knob, knob);
    cmds.push(PaintCmd::FillRoundedRect {
        rect: knob_rect,
        radius: knob * 0.5,
        color: if on {
            palette.text_on_accent
        } else {
            palette.text_primary
        },
    });
}
