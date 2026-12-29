//! Painting for single-line text fields, including focus, selection, caret and IME underline.

use mako_core::Rect;
use mako_theme::ThemeSpec;

use crate::events::FontWeight;
use crate::paint::{PaintCmd, TextAlign};
use crate::text_field::{FIELD_PADDING_X, FieldEditView, char_len, slice_chars, text_width};

pub(crate) fn paint_text_field(
    cmds: &mut Vec<PaintCmd>,
    rect: Rect,
    value: &str,
    placeholder: &str,
    font_size: f32,
    edit: Option<FieldEditView<'_>>,
    theme: &ThemeSpec,
) {
    let p = &theme.palette;
    let focused = edit.is_some();
    cmds.push(PaintCmd::FillRoundedRect {
        rect,
        radius: 8.0,
        color: p.inset_bg,
    });
    cmds.push(PaintCmd::StrokeRoundedRect {
        rect,
        radius: 8.0,
        width: 1.5,
        color: if focused { p.accent } else { p.border_subtle },
    });

    let text_rect = Rect::new(
        rect.x + FIELD_PADDING_X,
        rect.y + 6.0,
        (rect.width - FIELD_PADDING_X * 2.0).max(1.0),
        (rect.height - 12.0).max(1.0),
    );
    let len = char_len(value);
    let (display, caret_chars, sel_start, sel_end, preedit) = match edit {
        Some(edit) => {
            let anchor = edit.anchor.min(len);
            let caret = edit.caret.min(len);
            let start = anchor.min(caret);
            let end = anchor.max(caret);
            let mut text = slice_chars(value, 0, start);
            text.push_str(edit.preedit);
            text.push_str(&slice_chars(value, end, len));
            (
                text,
                start + char_len(edit.preedit),
                start,
                end,
                edit.preedit,
            )
        }
        None => (value.to_string(), len, 0, 0, ""),
    };

    if focused && preedit.is_empty() && sel_end > sel_start {
        let start_x = text_rect.x + text_width(&slice_chars(value, 0, sel_start), font_size);
        let end_x = text_rect.x + text_width(&slice_chars(value, 0, sel_end), font_size);
        let left = start_x.clamp(text_rect.x, text_rect.right());
        let right = end_x.clamp(left, text_rect.right());
        if right > left {
            cmds.push(PaintCmd::FillRoundedRect {
                rect: Rect::new(left, text_rect.y, right - left, text_rect.height),
                radius: 3.0,
                color: p.accent.with_alpha(0x55),
            });
        }
    }

    let empty = display.is_empty();
    let shown = if empty { placeholder } else { &display };
    if !shown.is_empty() {
        cmds.push(PaintCmd::Text {
            rect: text_rect,
            text: shown.to_string(),
            font_size,
            weight: FontWeight::Regular,
            color: if empty {
                p.text_secondary
            } else {
                p.text_primary
            },
            align: TextAlign::Left,
            fade_left: 0.0,
            fade_bg: p.inset_bg,
            ellipsis: true,
            quantized_sizes: None,
        });
    }

    if focused {
        let prefix = slice_chars(&display, 0, caret_chars.min(char_len(&display)));
        let caret_x = (text_rect.x + text_width(&prefix, font_size))
            .clamp(text_rect.x, (text_rect.right() - 1.5).max(text_rect.x));
        cmds.push(PaintCmd::FillRoundedRect {
            rect: Rect::new(
                caret_x,
                text_rect.y + 1.0,
                1.5,
                (text_rect.height - 2.0).max(1.0),
            ),
            radius: 0.5,
            color: p.accent,
        });
        if !preedit.is_empty() {
            let start_x = (text_rect.x + text_width(&slice_chars(value, 0, sel_start), font_size))
                .clamp(text_rect.x, text_rect.right());
            let end_x =
                (start_x + text_width(preedit, font_size)).clamp(start_x, text_rect.right());
            if end_x > start_x {
                cmds.push(PaintCmd::FillRoundedRect {
                    rect: Rect::new(start_x, text_rect.bottom() + 1.0, end_x - start_x, 1.5),
                    radius: 0.5,
                    color: p.accent,
                });
            }
        }
    }
}
