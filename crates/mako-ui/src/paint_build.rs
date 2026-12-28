use mako_core::{ColorMode, Rect};
use mako_glass::TrafficLightOrbKind;
use mako_theme::{ButtonRole, MaterialStyle, SurfaceRole, ThemeSpec};

use crate::events::{FontWeight, TrafficButton};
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
    let mut cmds = Vec::with_capacity(tree.nodes.len() * 3 + 28);
    let p = &theme.palette;
    let dark = theme.mode == ColorMode::Dark;
    let body = Rect::new(0.0, 0.0, tree.window_size.width, tree.window_size.height);
    let mut clipped_sidebar = false;

    for node in &tree.nodes {
        if node.in_sidebar_body {
            if let Some(vp) = tree.sidebar_viewport {
                if !clipped_sidebar {
                    cmds.push(PaintCmd::PushClip(vp));
                    clipped_sidebar = true;
                }
                if node.rect.bottom() < vp.y - 2.0 || node.rect.y > vp.bottom() + 2.0 {
                    continue;
                }
            }
        } else if clipped_sidebar {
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
                    ellipsis: true,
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
                let (bg, radius, rim) = match role {
                    SurfaceRole::Window => (p.window_bg, 0.0, p.border_subtle),
                    SurfaceRole::Glass => {
                        (p.sidebar_bg, theme.chrome.sidebar_radius, p.border_subtle)
                    }
                    SurfaceRole::Inset => (p.inset_bg, theme.hints.inset_radius, p.border_subtle),
                    SurfaceRole::Popup => (p.popup_bg, theme.hints.menu_radius, p.border_subtle),
                    SurfaceRole::Card => (p.card_bg, 10.0, p.card_rim),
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
                    color: rim,
                });
            }
            ResolvedKind::Divider => {
                let y = (node.rect.y + node.rect.height * 0.5).round();
                cmds.push(PaintCmd::FillRoundedRect {
                    rect: Rect::new(node.rect.x + 8.0, y, (node.rect.width - 16.0).max(0.0), 1.0),
                    radius: 0.0,
                    color: p.divider,
                });
            }
            ResolvedKind::Button {
                id,
                label,
                sublabel,
                left_tag,
                icon,
                role,
                font_size,
                font_weight,
                text_align,
                keypad_style,
                selected,
                disabled,
                circular,
                ..
            } => {
                let hovered = !disabled && state.hovered_button == Some(id.as_str());
                let pressed = !disabled && state.pressed_button == Some(id.as_str());
                let (top, bottom, text_color, draw_border) = theme.button_appearance(
                    *role,
                    hovered,
                    pressed,
                    *selected,
                    *disabled,
                    state.active_window,
                    *keypad_style,
                );
                let radius = match *role {
                    ButtonRole::ListRow => 9.0,
                    ButtonRole::Card => 8.0,
                    _ if *circular => node.rect.width.min(node.rect.height) * 0.5,
                    _ if *keypad_style => {
                        theme.hints.keypad_button_radius.min(node.rect.height * 0.5)
                    }
                    _ => theme.hints.button_radius.min(node.rect.height * 0.5),
                };

                if *role == ButtonRole::Toolbar && theme.material == MaterialStyle::LiquidGlass {
                    cmds.push(PaintCmd::ToolbarGlass {
                        rect: node.rect,
                        radius,
                        tokens: theme.toolbar_glass,
                        hovered,
                        pressed,
                        disabled: *disabled,
                    });
                } else {
                    if top.a > 0 || bottom.a > 0 {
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
                    }
                    if draw_border {
                        cmds.push(PaintCmd::StrokeRoundedRect {
                            rect: node.rect,
                            radius,
                            width: theme.hints.border_width,
                            color: if *role == ButtonRole::Card {
                                p.card_rim
                            } else if hovered {
                                p.border_strong
                            } else {
                                p.border_subtle
                            },
                        });
                    }
                }

                if *role == ButtonRole::Card && *selected {
                    cmds.push(PaintCmd::FillRoundedRect {
                        rect: Rect::new(
                            node.rect.x + 2.5,
                            node.rect.y + 5.0,
                            2.5,
                            (node.rect.height - 10.0).max(2.0),
                        ),
                        radius: 1.25,
                        color: p.accent,
                    });
                }

                if let Some(kind) = icon {
                    cmds.push(PaintCmd::Icon {
                        rect: node.rect,
                        icon: *kind,
                        color: text_color,
                    });
                } else if *role == ButtonRole::ListRow && sublabel.is_some() {
                    let pad = 10.0;
                    let w = (node.rect.width - pad * 2.0).max(0.0);
                    if let Some(sub) = sublabel {
                        cmds.push(PaintCmd::Text {
                            rect: Rect::new(node.rect.x + pad, node.rect.y + 4.0, w, 18.0),
                            text: sub.clone(),
                            font_size: 11.5,
                            weight: FontWeight::Regular,
                            color: p.text_secondary,
                            align: TextAlign::Left,
                            fade_left: 0.0,
                            fade_bg: top,
                            ellipsis: true,
                            quantized_sizes: None,
                        });
                    }
                    cmds.push(PaintCmd::Text {
                        rect: Rect::new(node.rect.x + pad, node.rect.y + 21.0, w, 22.0),
                        text: label.clone(),
                        font_size: *font_size,
                        weight: FontWeight::Semibold,
                        color: text_color,
                        align: TextAlign::Left,
                        fade_left: 0.0,
                        fade_bg: top,
                        ellipsis: true,
                        quantized_sizes: None,
                    });
                } else if let Some(tag) = left_tag {
                    cmds.push(PaintCmd::Text {
                        rect: Rect::new(node.rect.x + 8.0, node.rect.y, 32.0, node.rect.height),
                        text: tag.clone(),
                        font_size: 10.0,
                        weight: FontWeight::Semibold,
                        color: if *selected {
                            p.accent
                        } else {
                            p.text_secondary
                        },
                        align: TextAlign::Left,
                        fade_left: 0.0,
                        fade_bg: top,
                        ellipsis: false,
                        quantized_sizes: None,
                    });
                    cmds.push(PaintCmd::Text {
                        rect: Rect::new(
                            node.rect.x + 40.0,
                            node.rect.y,
                            (node.rect.width - 48.0).max(0.0),
                            node.rect.height,
                        ),
                        text: label.clone(),
                        font_size: *font_size,
                        weight: *font_weight,
                        color: text_color,
                        align: TextAlign::Right,
                        fade_left: 0.0,
                        fade_bg: top,
                        ellipsis: true,
                        quantized_sizes: None,
                    });
                } else if !label.is_empty() {
                    cmds.push(PaintCmd::Text {
                        rect: node.rect,
                        text: label.clone(),
                        font_size: *font_size,
                        weight: *font_weight,
                        color: text_color,
                        align: *text_align,
                        fade_left: 0.0,
                        fade_bg: top,
                        ellipsis: false,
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
                ellipsis,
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
                    ellipsis: *ellipsis,
                    quantized_sizes: *quantized_sizes,
                });
            }
            ResolvedKind::Container { .. } => {}
        }
    }

    if clipped_sidebar {
        cmds.push(PaintCmd::PopClip);
    }

    if let Some(vp) = tree.sidebar_viewport
        && tree.sidebar_max_scroll > 1.0
    {
        cmds.push(PaintCmd::OverlayScrollbar {
            viewport: vp,
            scroll: tree.sidebar_scroll,
            max_scroll: tree.sidebar_max_scroll,
            color: p.text_secondary,
        });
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
    let dark = theme.mode == ColorMode::Dark;
    let show_glyph = state.hovered_traffic.is_some();
    let specs = [
        (TrafficButton::Close, TrafficLightOrbKind::Close, false),
        (
            TrafficButton::Minimize,
            TrafficLightOrbKind::Minimize,
            false,
        ),
        (TrafficButton::Zoom, TrafficLightOrbKind::Zoom, true),
    ];
    for ((btn, kind, disabled), rect) in specs.into_iter().zip(tree.traffic_lights) {
        cmds.push(PaintCmd::TrafficLight {
            rect,
            kind,
            active_window: state.active_window,
            show_glyph,
            pressed: state.pressed_traffic == Some(btn),
            disabled,
            dark,
        });
    }
}
