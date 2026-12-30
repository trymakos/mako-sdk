use mako_core::{Color, ColorMode, Rect, Size};
use mako_theme::{MaterialStyle, SurfaceRole, ThemeSpec};

use crate::anim::UiAnimator;
use crate::events::{FontWeight, TrafficButton};
use crate::paint::{PaintCmd, PaintList, TextAlign};
use crate::paint_button::{paint_button_node, paint_traffic_lights};
use crate::popup_paint::append_popup_commands;
use crate::resolved::{MenuGeometry, ResolvedKind, ResolvedTree};
use crate::slider::paint_slider;
use crate::switch::paint_switch;
use crate::text_field::FieldEditView;
use crate::text_field_paint::paint_text_field;
use crate::tooltip::paint_tooltip;

pub(crate) struct InteractionState<'a, M> {
    pub active_window: bool,
    pub hovered_button: Option<&'a str>,
    pub pressed_button: Option<&'a str>,
    pub hovered_traffic: Option<TrafficButton>,
    pub pressed_traffic: Option<TrafficButton>,
    pub inline_popup: Option<MenuGeometry<M>>,
    pub inline_submenu: Option<MenuGeometry<M>>,
    pub hovered_menu_row: Option<usize>,
    pub hovered_submenu_row: Option<usize>,
    pub anim: &'a UiAnimator,
    pub live_window_size: Size,
    pub sidebar_t: f32,
    pub focused_button: Option<&'a str>,
    pub field_edit: Option<FieldEditView<'a>>,
}

fn intersect_rect(a: Rect, b: Rect) -> Rect {
    let x0 = a.x.max(b.x);
    let y0 = a.y.max(b.y);
    let x1 = a.right().min(b.right());
    let y1 = a.bottom().min(b.bottom());
    Rect::new(x0, y0, (x1 - x0).max(0.0), (y1 - y0).max(0.0))
}

fn shift_rect(r: Rect, dx: f32) -> Rect {
    Rect::new(r.x + dx, r.y, r.width, r.height)
}

/// Emits a backend-agnostic `PaintList` from the resolved layout tree and active `ThemeSpec`.
pub(crate) fn build_paint_list<M: Clone>(
    tree: &ResolvedTree<M>,
    theme: &ThemeSpec,
    state: &InteractionState<'_, M>,
) -> PaintList {
    let mut cmds = Vec::with_capacity(tree.nodes.len() * 3 + 32);
    let p = &theme.palette;
    let dark = theme.mode == ColorMode::Dark;
    let live_size = state.live_window_size;
    let body = Rect::new(0.0, 0.0, live_size.width, live_size.height);
    let morphing_size = (live_size.width - tree.window_size.width).abs() > 0.5
        || (live_size.height - tree.window_size.height).abs() > 0.5;
    // Right-align interior during pure width morphs (Basic <-> Scientific) so the right keypad stays anchored.
    let width_only_morph = (live_size.height - tree.window_size.height).abs() <= 0.5
        && (live_size.width - tree.window_size.width).abs() > 0.5
        && !state.anim.anchor_right;
    let content_dx = if width_only_morph {
        live_size.width - tree.window_size.width
    } else {
        0.0
    };

    let sb_frame = tree.sidebar_frame_rect.map(|r| shift_rect(r, content_dx));
    let sb_animating = state.sidebar_t < 0.995;
    let sb_clip = match (tree.sidebar_viewport, sb_frame) {
        (Some(vp), Some(sf)) => Some(intersect_rect(shift_rect(vp, content_dx), sf)),
        (Some(vp), None) => Some(shift_rect(vp, content_dx)),
        _ => None,
    };
    let sidebar_pill = state.anim.sidebar_pill();
    let mut clipped_body = false;
    let mut clipped_sidebar = false;
    let mut active_scroll_clip: Option<Rect> = None;
    let mut drew_sidebar_pill = false;
    let mut pending_tooltip: Option<(String, Rect)> = None;

    for node in &tree.nodes {
        let is_top_left_chrome = !node.in_sidebar_body
            && node.rect.y < tree.header_rect.bottom()
            && node.rect.x < tree.header_rect.x + 140.0;
        let node_dx = if is_top_left_chrome { 0.0 } else { content_dx };
        let rect = shift_rect(node.rect, node_dx);

        if node.in_sidebar_body {
            if let Some(vp) = sb_clip {
                if !clipped_sidebar {
                    cmds.push(PaintCmd::PushClip(vp));
                    clipped_sidebar = true;
                }
                if !drew_sidebar_pill {
                    drew_sidebar_pill = true;
                    if let Some(pill) = sidebar_pill {
                        let base = if dark { p.row_hover } else { p.row_selected };
                        let a = (f32::from(base.a) * pill.alpha).round() as u8;
                        if a > 0 {
                            cmds.push(PaintCmd::FillRoundedRect {
                                rect: shift_rect(pill.rect, content_dx),
                                radius: 9.0,
                                color: base.with_alpha(a),
                            });
                        }
                    }
                }
                if rect.bottom() < vp.y - 2.0 || rect.y > vp.bottom() + 2.0 {
                    continue;
                }
            }
        } else if clipped_sidebar {
            cmds.push(PaintCmd::PopClip);
            clipped_sidebar = false;
        }

        let next_scroll_clip = node.scroll_clip.map(|vp| shift_rect(vp, node_dx));
        if next_scroll_clip != active_scroll_clip {
            if active_scroll_clip.is_some() {
                cmds.push(PaintCmd::PopClip);
            }
            if let Some(vp) = next_scroll_clip {
                cmds.push(PaintCmd::PushClip(vp));
            }
            active_scroll_clip = next_scroll_clip;
        }
        if let Some(vp) = active_scroll_clip
            && (rect.bottom() < vp.y - 2.0 || rect.y > vp.bottom() + 2.0)
        {
            continue;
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
                if morphing_size && !clipped_body {
                    cmds.push(PaintCmd::PushClip(body));
                    clipped_body = true;
                }
            }
            ResolvedKind::SheetBackdrop => {
                cmds.push(PaintCmd::FillRoundedRect {
                    rect,
                    radius: 0.0,
                    color: Color::rgba(0, 0, 0, 140),
                });
            }
            ResolvedKind::Titlebar { title } => {
                let tb = Rect::new(0.0, rect.y, live_size.width, rect.height);
                cmds.push(PaintCmd::LinearGradientRoundedRect {
                    rect: tb,
                    radius: 0.0,
                    top: p.titlebar_top,
                    bottom: p.titlebar_bottom,
                });
                cmds.push(PaintCmd::Text {
                    rect: tb,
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
                    rect: Rect::new(0.0, tb.bottom() - 1.0, tb.width, 1.0),
                    radius: 0.0,
                    color: p.border_subtle,
                });
            }
            ResolvedKind::SidebarFrame => {
                let radius = theme
                    .chrome
                    .sidebar_radius
                    .min(rect.width * 0.5)
                    .min(rect.height * 0.5);
                if theme.material == MaterialStyle::LiquidGlass {
                    cmds.push(PaintCmd::GlassPanel {
                        rect,
                        radius,
                        tint: p.sidebar_bg,
                        spec_top: p.spec_top,
                        spec_bottom: p.spec_bottom,
                        profile: theme.glass,
                        dark,
                    });
                } else {
                    cmds.push(PaintCmd::FillRoundedRect {
                        rect,
                        radius,
                        color: p.sidebar_bg,
                    });
                    cmds.push(PaintCmd::StrokeRoundedRect {
                        rect,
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
                        rect,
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
                    rect,
                    radius,
                    color: bg,
                });
                cmds.push(PaintCmd::StrokeRoundedRect {
                    rect,
                    radius,
                    width: theme.hints.border_width,
                    color: rim,
                });
            }
            ResolvedKind::Divider => {
                let y = (rect.y + rect.height * 0.5).round();
                cmds.push(PaintCmd::FillRoundedRect {
                    rect: Rect::new(rect.x + 8.0, y, (rect.width - 16.0).max(0.0), 1.0),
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
                toggle,
                tooltip,
                font_size,
                font_weight,
                text_align,
                keypad_style,
                selected,
                disabled,
                circular,
                ..
            } => {
                if let Some(on) = toggle {
                    paint_switch(
                        &mut cmds,
                        rect,
                        *on,
                        state.focused_button == Some(id.as_str()),
                        state.hovered_button == Some(id.as_str()),
                        state.pressed_button == Some(id.as_str()),
                        theme,
                    );
                } else {
                    paint_button_node(
                        &mut cmds,
                        rect,
                        node.rect,
                        node.in_sidebar_body,
                        tree.sidebar_header_rect,
                        sb_frame,
                        sb_animating,
                        sidebar_pill.is_some(),
                        id,
                        label,
                        sublabel.as_deref(),
                        left_tag.as_deref(),
                        *icon,
                        *role,
                        *font_size,
                        *font_weight,
                        *text_align,
                        *keypad_style,
                        *selected,
                        *disabled,
                        *circular,
                        theme,
                        state,
                    );
                }
                if toggle.is_none() && state.focused_button == Some(id.as_str()) {
                    let radius = theme.hints.button_radius.min(rect.height * 0.5);
                    cmds.push(PaintCmd::StrokeRoundedRect {
                        rect: rect.expand(1.0),
                        radius,
                        width: 2.0,
                        color: p.accent,
                    });
                }
                if let Some(text) = tooltip
                    && (state.hovered_button == Some(id.as_str())
                        || state.focused_button == Some(id.as_str()))
                {
                    pending_tooltip = Some((text.clone(), rect));
                }
            }
            ResolvedKind::TextField {
                id,
                value,
                placeholder,
                font_size,
                ..
            } => {
                let edit = state.field_edit.filter(|edit| edit.field_id == id.as_str());
                paint_text_field(&mut cmds, rect, value, placeholder, *font_size, edit, theme);
            }
            ResolvedKind::Slider {
                id,
                value,
                min,
                max,
                tooltip,
                ..
            } => {
                paint_slider(
                    &mut cmds,
                    rect,
                    *value,
                    *min,
                    *max,
                    state.focused_button == Some(id.as_str()),
                    theme,
                );
                if let Some(text) = tooltip
                    && state.focused_button == Some(id.as_str())
                {
                    pending_tooltip = Some((text.clone(), rect));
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
                    rect,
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
            ResolvedKind::Container { .. }
            | ResolvedKind::List { .. }
            | ResolvedKind::Table { .. } => {}
        }
    }

    if active_scroll_clip.is_some() {
        cmds.push(PaintCmd::PopClip);
    }
    if clipped_sidebar {
        cmds.push(PaintCmd::PopClip);
    }

    for sv in &tree.scroll_views {
        if sv.max_scroll > 1.0 {
            cmds.push(PaintCmd::OverlayScrollbar {
                viewport: shift_rect(sv.viewport, content_dx),
                scroll: sv.scroll_y,
                max_scroll: sv.max_scroll,
                color: p.text_secondary,
            });
        }
    }

    if let Some(vp) = sb_clip
        && tree.sidebar_max_scroll > 1.0
        && state.sidebar_t > 0.45
    {
        cmds.push(PaintCmd::OverlayScrollbar {
            viewport: vp,
            scroll: tree.sidebar_scroll,
            max_scroll: tree.sidebar_max_scroll,
            color: p.text_secondary,
        });
    }

    if clipped_body {
        cmds.push(PaintCmd::PopClip);
    }

    paint_traffic_lights(tree, theme, state, &mut cmds);

    if let Some(menu_geom) = &state.inline_popup {
        append_popup_commands(
            menu_geom,
            theme,
            state.hovered_menu_row,
            None,
            1.0,
            1.0,
            false,
            &mut cmds,
        );
    }
    if let Some(submenu_geom) = &state.inline_submenu {
        append_popup_commands(
            submenu_geom,
            theme,
            state.hovered_submenu_row,
            None,
            1.0,
            1.0,
            false,
            &mut cmds,
        );
    }

    if let Some((text, anchor)) = pending_tooltip {
        paint_tooltip(&mut cmds, anchor, &text, live_size, theme);
    }

    PaintList {
        size: live_size,
        commands: cmds,
    }
}
