use mako_core::{Color, ColorMode, Rect};
use mako_theme::{ButtonRole, MaterialStyle, SurfaceRole, ThemeSpec};

use crate::events::{FontWeight, TrafficButton, TrafficGlyph};
use crate::paint::{PaintCmd, PaintList, TextAlign};
use crate::popup_paint::append_popup_commands;
use crate::resolved::{MenuGeometry, ResolvedKind, ResolvedTree};

pub(crate) struct InteractionState<'a, M> {
    pub active_window: bool,
    pub hovered_button: Option<&'a str>,
    pub pressed_button: Option<&'a str>,
    pub hovered_traffic: Option<TrafficButton>,
    pub pressed_traffic: Option<TrafficButton>,
    pub inline_popup: Option<MenuGeometry<M>>,
    pub hovered_menu_row: Option<usize>,
}

/// Emits a backend-agnostic `PaintList` from the resolved layout tree and active `ThemeSpec`.
pub(crate) fn build_paint_list<M: Clone>(
    tree: &ResolvedTree<M>,
    theme: &ThemeSpec,
    state: &InteractionState<'_, M>,
) -> PaintList {
    let mut cmds = Vec::with_capacity(tree.nodes.len() * 3 + 24);
    let p = &theme.palette;
    let dark = theme.mode == ColorMode::Dark;
    let body = Rect::new(0.0, 0.0, tree.window_size.width, tree.window_size.height);
    let mut clipped_sidebar = false;

    for node in &tree.nodes {
        let in_sidebar = tree.sidebar_clip_rect.is_some_and(|sb| {
            matches!(
                node.kind,
                ResolvedKind::Button { .. } | ResolvedKind::Label { .. }
            ) && node.rect.x >= sb.x - 1.0
                && node.rect.right() <= sb.right() + 1.0
                && node.rect.y >= sb.y - 1.0
        });
        if in_sidebar && !clipped_sidebar {
            if let Some(sb) = tree.sidebar_clip_rect {
                cmds.push(PaintCmd::PushClip(sb));
                clipped_sidebar = true;
            }
        } else if !in_sidebar && clipped_sidebar {
            cmds.push(PaintCmd::PopClip);
            clipped_sidebar = false;
        }

        match &node.kind {
            ResolvedKind::WindowBackdrop => {
                cmds.push(PaintCmd::WindowBodyShadow {
                    body,
                    radius: theme.chrome.window_radius,
                    body_color: p.window_bg,
                    spec_top: p.spec_top,
                    spec_bottom: p.spec_bottom,
                    active: state.active_window,
                    dark,
                });
            }
            ResolvedKind::Titlebar { title } => {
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
                    weight: FontWeight::Semibold,
                    color: p.text_primary,
                    align: TextAlign::Center,
                    fade_left: 0.0,
                    fade_bg: p.titlebar_top,
                    quantized_sizes: None,
                });
                cmds.push(PaintCmd::FillRoundedRect {
                    rect: Rect::new(node.rect.x, node.rect.bottom() - 1.0, node.rect.width, 1.0),
                    radius: 0.0,
                    color: p.border_subtle,
                });
            }
            ResolvedKind::SidebarFrame => {
                let radius = theme.chrome.sidebar_radius;
                if theme.material == MaterialStyle::LiquidGlass {
                    cmds.push(PaintCmd::GlassPanel {
                        rect: node.rect,
                        radius,
                        tint: p.sidebar_bg,
                        spec_top: p.spec_top,
                        spec_bottom: p.spec_bottom,
                        profile: theme.glass,
                        dark,
                    });
                } else {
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
            }
            ResolvedKind::Panel { role } => {
                if *role == SurfaceRole::Inset && !theme.chrome.show_display_box {
                    continue;
                }
                if *role == SurfaceRole::Glass && theme.material == MaterialStyle::LiquidGlass {
                    cmds.push(PaintCmd::GlassPanel {
                        rect: node.rect,
                        radius: theme.chrome.sidebar_radius,
                        tint: p.sidebar_bg,
                        spec_top: p.spec_top,
                        spec_bottom: p.spec_bottom,
                        profile: theme.glass,
                        dark,
                    });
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
                icon,
                role,
                font_size,
                font_weight,
                keypad_style,
                selected,
                circular,
                ..
            } => {
                let hovered = state.hovered_button == Some(id.as_str());
                let pressed = state.pressed_button == Some(id.as_str());
                let (top, bottom, text_color, draw_border) = theme.button_appearance(
                    *role,
                    hovered,
                    pressed,
                    *selected,
                    state.active_window,
                    *keypad_style,
                );
                let radius = if *circular {
                    node.rect.width.min(node.rect.height) * 0.5
                } else if *keypad_style {
                    theme.hints.keypad_button_radius.min(node.rect.height * 0.5)
                } else {
                    theme.hints.button_radius.min(node.rect.height * 0.5)
                };

                if *role == ButtonRole::Toolbar && theme.material == MaterialStyle::LiquidGlass {
                    cmds.push(PaintCmd::ToolbarGlass {
                        rect: node.rect,
                        radius,
                        tokens: theme.toolbar_glass,
                        hovered,
                        pressed,
                    });
                } else {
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
                    if draw_border {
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
                    }
                }

                if let Some(kind) = icon {
                    cmds.push(PaintCmd::Icon {
                        rect: node.rect,
                        icon: *kind,
                        color: text_color,
                    });
                } else if !label.is_empty() {
                    cmds.push(PaintCmd::Text {
                        rect: node.rect,
                        text: label.clone(),
                        font_size: *font_size,
                        weight: *font_weight,
                        color: text_color,
                        align: TextAlign::Center,
                        fade_left: 0.0,
                        fade_bg: top,
                        quantized_sizes: None,
                    });
                }
            }
            ResolvedKind::Label {
                text,
                font_size,
                weight,
                align,
                secondary,
                color_override,
                fade_left,
                quantized_sizes,
                ..
            } => {
                let color = color_override.unwrap_or(if *secondary {
                    p.text_secondary
                } else {
                    p.text_primary
                });
                let fade_bg = if theme.chrome.show_display_box && *fade_left > 0.0 {
                    p.inset_bg
                } else {
                    p.window_bg
                };
                cmds.push(PaintCmd::Text {
                    rect: node.rect,
                    text: text.clone(),
                    font_size: *font_size,
                    weight: *weight,
                    color,
                    align: *align,
                    fade_left: *fade_left,
                    fade_bg,
                    quantized_sizes: *quantized_sizes,
                });
            }
            ResolvedKind::Container { .. } => {}
        }
    }

    if clipped_sidebar {
        cmds.push(PaintCmd::PopClip);
    }

    paint_traffic_lights(tree, theme, state, &mut cmds);

    if let Some(menu_geom) = &state.inline_popup {
        append_popup_commands(menu_geom, theme, state.hovered_menu_row, false, &mut cmds);
    }

    PaintList {
        size: tree.window_size,
        commands: cmds,
    }
}

fn paint_traffic_lights<M>(
    tree: &ResolvedTree<M>,
    theme: &ThemeSpec,
    state: &InteractionState<'_, M>,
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
