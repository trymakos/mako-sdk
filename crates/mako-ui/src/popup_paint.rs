use mako_core::{Color, ColorMode, Rect, Size};
use mako_theme::{MaterialStyle, ThemeSpec};

use crate::events::{FontWeight, IconKind, MenuItem};
use crate::paint::{PaintCmd, PaintList, TextAlign};
use crate::resolved::MenuGeometry;

/// Builds a standalone `PaintList` for a floating OS Liquid Glass popup window.
///
/// The popup coordinates are translated to `(0, 0)` in local popup space.
pub fn build_popup_paint_list<M: Clone>(
    geom: &MenuGeometry<M>,
    theme: &ThemeSpec,
    hovered_row: Option<usize>,
) -> PaintList {
    let local = MenuGeometry {
        bounds: Rect::new(0.0, 0.0, geom.bounds.width, geom.bounds.height),
        rows: geom
            .rows
            .iter()
            .map(|(r, item)| {
                (
                    Rect::new(r.x - geom.bounds.x, r.y - geom.bounds.y, r.width, r.height),
                    item.clone(),
                )
            })
            .collect(),
    };
    let mut cmds = Vec::with_capacity(local.rows.len() * 4 + 8);
    append_popup_commands(&local, theme, hovered_row, true, &mut cmds);
    PaintList {
        size: Size::new(local.bounds.width, local.bounds.height),
        commands: cmds,
    }
}

pub(crate) fn append_popup_commands<M>(
    geom: &MenuGeometry<M>,
    theme: &ThemeSpec,
    hovered_row: Option<usize>,
    standalone: bool,
    cmds: &mut Vec<PaintCmd>,
) {
    let p = &theme.palette;
    let dark = theme.mode == ColorMode::Dark;
    let radius = theme.hints.menu_radius;

    if standalone {
        if theme.material == MaterialStyle::LiquidGlass {
            cmds.push(PaintCmd::GlassPanel {
                rect: geom.bounds,
                radius,
                tint: p.popup_bg,
                spec_top: p.spec_top,
                spec_bottom: p.spec_bottom,
                profile: theme.glass,
                dark,
            });
        } else {
            cmds.push(PaintCmd::WindowBodyShadow {
                body: geom.bounds,
                radius,
                body_color: p.popup_bg,
                spec_top: p.spec_top,
                spec_bottom: p.spec_bottom,
                active: true,
                dark,
            });
        }
    } else {
        cmds.push(PaintCmd::FillRoundedRect {
            rect: geom.bounds.expand(2.0),
            radius: radius + 2.0,
            color: Color::rgba(0, 0, 0, 64),
        });
        if theme.material == MaterialStyle::LiquidGlass {
            cmds.push(PaintCmd::GlassPanel {
                rect: geom.bounds,
                radius,
                tint: p.popup_bg,
                spec_top: p.spec_top,
                spec_bottom: p.spec_bottom,
                profile: theme.glass,
                dark,
            });
        } else {
            cmds.push(PaintCmd::FillRoundedRect {
                rect: geom.bounds,
                radius,
                color: p.popup_bg,
            });
            cmds.push(PaintCmd::StrokeRoundedRect {
                rect: geom.bounds,
                radius,
                width: theme.hints.border_width,
                color: p.border_strong,
            });
        }
    }

    let has_gutter = geom.rows.iter().any(|(_, item)| {
        matches!(
            item,
            MenuItem::Action { checked: true, .. } | MenuItem::Action { icon: Some(_), .. }
        )
    });
    let text_left = if has_gutter { 26.0 } else { 10.0 };

    for (idx, (row_rect, item)) in geom.rows.iter().enumerate() {
        match item {
            MenuItem::Separator => {
                let y = row_rect.y + row_rect.height * 0.5;
                cmds.push(PaintCmd::FillRoundedRect {
                    rect: Rect::new(row_rect.x + 8.0, y, row_rect.width - 16.0, 1.0),
                    radius: 0.0,
                    color: p.border_subtle,
                });
            }
            MenuItem::Action {
                label,
                shortcut,
                enabled,
                checked,
                destructive,
                icon,
                ..
            } => {
                let hovered = *enabled && hovered_row == Some(idx);
                if hovered {
                    cmds.push(PaintCmd::FillRoundedRect {
                        rect: *row_rect,
                        radius: (radius - 5.0).max(4.0),
                        color: p.menu_hover_bg,
                    });
                }
                let text_color = if !enabled {
                    p.text_secondary
                } else if hovered {
                    p.menu_hover_text
                } else if *destructive {
                    p.destructive
                } else {
                    p.text_primary
                };

                if has_gutter {
                    let gutter = Rect::new(row_rect.x + 6.0, row_rect.y, 16.0, row_rect.height);
                    if *checked {
                        cmds.push(PaintCmd::Icon {
                            rect: gutter,
                            icon: IconKind::Checkmark,
                            color: text_color,
                        });
                    } else if let Some(kind) = icon {
                        cmds.push(PaintCmd::Icon {
                            rect: gutter,
                            icon: *kind,
                            color: text_color,
                        });
                    }
                }

                let label_rect = Rect::new(
                    row_rect.x + text_left,
                    row_rect.y,
                    (row_rect.width - text_left - 10.0).max(0.0),
                    row_rect.height,
                );
                cmds.push(PaintCmd::Text {
                    rect: label_rect,
                    text: label.clone(),
                    font_size: 13.0,
                    weight: FontWeight::Regular,
                    color: text_color,
                    align: TextAlign::Left,
                    fade_left: 0.0,
                    fade_bg: p.popup_bg,
                    ellipsis: true,
                    quantized_sizes: None,
                });
                if let Some(sc) = shortcut {
                    cmds.push(PaintCmd::Text {
                        rect: label_rect,
                        text: sc.clone(),
                        font_size: 12.0,
                        weight: FontWeight::Regular,
                        color: if hovered {
                            p.menu_hover_text
                        } else {
                            p.text_secondary
                        },
                        align: TextAlign::Right,
                        fade_left: 0.0,
                        fade_bg: p.popup_bg,
                        ellipsis: false,
                        quantized_sizes: None,
                    });
                }
            }
        }
    }
}
