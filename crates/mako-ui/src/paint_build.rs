use mako_core::{Color, ColorMode, Point, Rect};
use mako_theme::{SurfaceRole, ThemeSpec};

use crate::events::{MenuItem, TrafficButton, TrafficGlyph};
use crate::paint::{PaintCmd, PaintList, TextAlign};
use crate::resolved::{MenuGeometry, ResolvedKind, ResolvedTree};

pub(crate) struct InteractionState<'a> {
    pub active_window: bool,
    pub hovered_button: Option<&'a str>,
    pub pressed_button: Option<&'a str>,
    pub hovered_traffic: Option<TrafficButton>,
    pub pressed_traffic: Option<TrafficButton>,
    pub menu_anchor: Option<Point>,
    pub hovered_menu_row: Option<usize>,
}

/// Emits a backend-agnostic `PaintList` from the resolved layout tree and active `ThemeSpec`.
pub(crate) fn build_paint_list<M: Clone>(
    tree: &ResolvedTree<M>,
    theme: &ThemeSpec,
    state: &InteractionState<'_>,
) -> PaintList {
    let mut cmds = Vec::with_capacity(tree.nodes.len() * 3 + 20);
    let p = &theme.palette;
    let body = Rect::new(0.0, 0.0, tree.window_size.width, tree.window_size.height);

    for node in &tree.nodes {
        match &node.kind {
            ResolvedKind::WindowBackdrop => {
                cmds.push(PaintCmd::WindowBodyShadow {
                    body,
                    radius: theme.chrome.window_radius,
                    body_color: p.window_bg,
                    spec_top: p.spec_top,
                    spec_bottom: p.spec_bottom,
                    active: state.active_window,
                    dark: theme.mode == ColorMode::Dark,
                });
            }
            ResolvedKind::Titlebar { title } => {
                // Radius 0.0: the window-body SDF clip cleanly rounds only the top corners.
                cmds.push(PaintCmd::LinearGradientRoundedRect {
                    rect: node.rect,
                    radius: 0.0,
                    top: p.titlebar_top,
                    bottom: p.titlebar_bottom,
                });
                cmds.push(PaintCmd::Text {
                    rect: node.rect,
                    text: title.clone(),
                    font_size: 13.0,
                    color: p.text_primary,
                    align: TextAlign::Center,
                });
                cmds.push(PaintCmd::FillRoundedRect {
                    rect: Rect::new(node.rect.x, node.rect.bottom() - 1.0, node.rect.width, 1.0),
                    radius: 0.0,
                    color: p.border_subtle,
                });
            }
            ResolvedKind::SidebarFrame => {
                let radius = theme.chrome.sidebar_radius;
                cmds.push(PaintCmd::FillRoundedRect {
                    rect: node.rect,
                    radius,
                    color: p.sidebar_bg,
                });
                cmds.push(PaintCmd::StrokeRoundedRect {
                    rect: node.rect,
                    radius,
                    width: theme.hints.border_width,
                    color: p.border_subtle,
                });
            }
            ResolvedKind::Panel { role } => {
                if *role == SurfaceRole::Inset && !theme.chrome.show_display_box {
                    continue;
                }
                let (bg, radius) = match role {
                    SurfaceRole::Window => (p.window_bg, 0.0),
                    SurfaceRole::Glass => (p.sidebar_bg, theme.chrome.sidebar_radius),
                    SurfaceRole::Inset => (p.inset_bg, theme.hints.inset_radius),
                    SurfaceRole::Popup => (p.popup_bg, theme.hints.menu_radius),
                };
                cmds.push(PaintCmd::FillRoundedRect {
                    rect: node.rect,
                    radius,
                    color: bg,
                });
                cmds.push(PaintCmd::StrokeRoundedRect {
                    rect: node.rect,
                    radius,
                    width: theme.hints.border_width,
                    color: p.border_subtle,
                });
            }
            ResolvedKind::Button {
                id,
                label,
                role,
                font_size,
                keypad_style,
                ..
            } => {
                let hovered = state.hovered_button == Some(id.as_str());
                let pressed = state.pressed_button == Some(id.as_str());
                let (top, bottom, text_color) = theme.button_colors(*role, hovered, pressed);
                let radius = if *keypad_style {
                    theme.hints.keypad_button_radius.min(node.rect.height * 0.5)
                } else {
                    theme.hints.button_radius.min(node.rect.height * 0.5)
                };
                if top == bottom {
                    cmds.push(PaintCmd::FillRoundedRect {
                        rect: node.rect,
                        radius,
                        color: top,
                    });
                } else {
                    cmds.push(PaintCmd::LinearGradientRoundedRect {
                        rect: node.rect,
                        radius,
                        top,
                        bottom,
                    });
                }
                cmds.push(PaintCmd::StrokeRoundedRect {
                    rect: node.rect,
                    radius,
                    width: theme.hints.border_width,
                    color: if hovered {
                        p.border_strong
                    } else {
                        p.border_subtle
                    },
                });
                cmds.push(PaintCmd::Text {
                    rect: node.rect,
                    text: label.clone(),
                    font_size: *font_size,
                    color: text_color,
                    align: TextAlign::Center,
                });
            }
            ResolvedKind::Label {
                text,
                font_size,
                align,
                secondary,
                color_override,
                ..
            } => {
                let color = color_override.unwrap_or(if *secondary {
                    p.text_secondary
                } else {
                    p.text_primary
                });
                cmds.push(PaintCmd::Text {
                    rect: node.rect,
                    text: text.clone(),
                    font_size: *font_size,
                    color,
                    align: *align,
                });
            }
            ResolvedKind::Container { .. } => {}
        }
    }

    paint_traffic_lights(tree, theme, state, &mut cmds);

    if let Some(anchor) = state.menu_anchor
        && let Some(menu_geom) = tree.resolve_menu(anchor)
    {
        paint_context_menu(&menu_geom, theme, state.hovered_menu_row, &mut cmds);
    }

    PaintList {
        size: tree.window_size,
        commands: cmds,
    }
}

fn paint_traffic_lights<M>(
    tree: &ResolvedTree<M>,
    theme: &ThemeSpec,
    state: &InteractionState<'_>,
    cmds: &mut Vec<PaintCmd>,
) {
    let p = &theme.palette;
    let show_glyphs = state.hovered_traffic.is_some();
    let specs = [
        (
            TrafficButton::Close,
            p.traffic_close,
            Some(TrafficGlyph::Close),
        ),
        (
            TrafficButton::Minimize,
            p.traffic_minimize,
            Some(TrafficGlyph::Minimize),
        ),
        (TrafficButton::Zoom, p.traffic_inactive, None),
    ];
    for ((btn, active_color, glyph), rect) in specs.into_iter().zip(tree.traffic_lights) {
        let mut color = if state.active_window || show_glyphs {
            active_color
        } else {
            p.traffic_inactive
        };
        if state.pressed_traffic == Some(btn) {
            color = color.mix(Color::BLACK, 0.22);
        }
        cmds.push(PaintCmd::TrafficLight {
            rect,
            color,
            border: Color::rgba(0, 0, 0, 56),
            glyph: if show_glyphs { glyph } else { None },
        });
    }
}

fn paint_context_menu<M>(
    geom: &MenuGeometry<M>,
    theme: &ThemeSpec,
    hovered_row: Option<usize>,
    cmds: &mut Vec<PaintCmd>,
) {
    let p = &theme.palette;
    let radius = theme.hints.menu_radius;
    cmds.push(PaintCmd::FillRoundedRect {
        rect: geom.bounds.expand(2.0),
        radius: radius + 2.0,
        color: Color::rgba(0, 0, 0, 56),
    });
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

    for (idx, (row_rect, item)) in geom.rows.iter().enumerate() {
        match item {
            MenuItem::Separator => {
                let y = row_rect.y + row_rect.height * 0.5;
                cmds.push(PaintCmd::FillRoundedRect {
                    rect: Rect::new(row_rect.x + 6.0, y, row_rect.width - 12.0, 1.0),
                    radius: 0.0,
                    color: p.border_subtle,
                });
            }
            MenuItem::Action {
                label,
                shortcut,
                enabled,
                ..
            } => {
                let hovered = *enabled && hovered_row == Some(idx);
                if hovered {
                    cmds.push(PaintCmd::FillRoundedRect {
                        rect: *row_rect,
                        radius: (radius - 4.0).max(3.0),
                        color: p.menu_hover_bg,
                    });
                }
                let text_color = if !enabled {
                    p.text_secondary
                } else if hovered {
                    p.menu_hover_text
                } else {
                    p.text_primary
                };
                let label_rect = Rect::new(
                    row_rect.x + 10.0,
                    row_rect.y,
                    (row_rect.width - 20.0).max(0.0),
                    row_rect.height,
                );
                cmds.push(PaintCmd::Text {
                    rect: label_rect,
                    text: label.clone(),
                    font_size: 13.0,
                    color: text_color,
                    align: TextAlign::Left,
                });
                if let Some(sc) = shortcut {
                    cmds.push(PaintCmd::Text {
                        rect: label_rect,
                        text: sc.clone(),
                        font_size: 12.0,
                        color: if hovered {
                            p.menu_hover_text
                        } else {
                            p.text_secondary
                        },
                        align: TextAlign::Right,
                    });
                }
            }
        }
    }
}
