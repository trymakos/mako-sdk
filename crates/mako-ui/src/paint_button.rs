use mako_core::{Color, ColorMode, Point, Rect};
use mako_glass::TrafficLightOrbKind;
use mako_theme::{ButtonRole, MaterialStyle, Palette, ThemeSpec};

use crate::events::{FontWeight, IconKind, TrafficButton};
use crate::paint::{PaintCmd, TextAlign};
use crate::paint_build::InteractionState;
use crate::resolved::ResolvedTree;

#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_button_node<M>(
    cmds: &mut Vec<PaintCmd>,
    rect: Rect,
    orig_rect: Rect,
    in_sidebar_body: bool,
    sidebar_header_rect: Option<Rect>,
    sb_frame: Option<Rect>,
    sb_animating: bool,
    sidebar_pill_active: bool,
    id: &str,
    label: &str,
    sublabel: Option<&str>,
    left_tag: Option<&str>,
    icon: Option<IconKind>,
    role: ButtonRole,
    font_size: f32,
    font_weight: FontWeight,
    text_align: TextAlign,
    keypad_style: bool,
    selected: bool,
    disabled: bool,
    circular: bool,
    theme: &ThemeSpec,
    state: &InteractionState<'_, M>,
) {
    let p = &theme.palette;
    let in_sb_hdr = !in_sidebar_body
        && sidebar_header_rect
            .is_some_and(|hr| hr.contains(Point::new(orig_rect.x + 2.0, orig_rect.y + 2.0)));
    let extra_sb_clip = sb_animating && in_sb_hdr && sb_frame.is_some();
    if extra_sb_clip && let Some(sf) = sb_frame {
        cmds.push(PaintCmd::PushClip(sf));
    }

    let hover_t = if disabled {
        0.0
    } else {
        state.anim.button_hover_t(id, state.hovered_button)
    };
    let press_t = if disabled {
        0.0
    } else {
        state.anim.button_press_t(id, state.pressed_button)
    };
    let (r_top, r_bot, r_txt, draw_border) = theme.button_appearance(
        role,
        false,
        false,
        selected,
        disabled,
        state.active_window,
        keypad_style,
    );
    let (h_top, h_bot, h_txt, _) = theme.button_appearance(
        role,
        true,
        false,
        selected,
        disabled,
        state.active_window,
        keypad_style,
    );
    let (p_top, p_bot, p_txt, _) = theme.button_appearance(
        role,
        false,
        true,
        selected,
        disabled,
        state.active_window,
        keypad_style,
    );
    let top = r_top.mix(h_top, hover_t).mix(p_top, press_t);
    let bottom = r_bot.mix(h_bot, hover_t).mix(p_bot, press_t);
    let text_color = r_txt.mix(h_txt, hover_t).mix(p_txt, press_t);

    // Tactile macOS press micro-squish on physical keys/buttons (never on ListRow).
    let squish = if role != ButtonRole::ListRow && press_t > 0.005 {
        (rect.width.min(rect.height) * 0.032 * press_t).min(1.6)
    } else {
        0.0
    };
    let btn_rect = if squish > 0.0 {
        Rect::new(
            rect.x + squish,
            rect.y + squish,
            (rect.width - squish * 2.0).max(2.0),
            (rect.height - squish * 2.0).max(2.0),
        )
    } else {
        rect
    };

    let radius = match role {
        ButtonRole::ListRow => 9.0,
        ButtonRole::Card => 8.0,
        _ if circular => btn_rect.width.min(btn_rect.height) * 0.5,
        _ if keypad_style => theme.hints.keypad_button_radius.min(btn_rect.height * 0.5),
        _ => theme.hints.button_radius.min(btn_rect.height * 0.5),
    };

    let handled_by_pill = role == ButtonRole::ListRow && in_sidebar_body && sidebar_pill_active;

    if role == ButtonRole::Toolbar && theme.material == MaterialStyle::LiquidGlass {
        cmds.push(PaintCmd::ToolbarGlass {
            rect: btn_rect,
            radius,
            tokens: theme.toolbar_glass,
            hovered: hover_t > 0.35,
            pressed: press_t > 0.35,
            disabled,
        });
    } else if !handled_by_pill {
        if top.a > 0 || bottom.a > 0 {
            if top == bottom {
                cmds.push(PaintCmd::FillRoundedRect {
                    rect: btn_rect,
                    radius,
                    color: top,
                });
            } else {
                cmds.push(PaintCmd::LinearGradientRoundedRect {
                    rect: btn_rect,
                    radius,
                    top,
                    bottom,
                });
            }
        }
        if draw_border {
            cmds.push(PaintCmd::StrokeRoundedRect {
                rect: btn_rect,
                radius,
                width: theme.hints.border_width,
                color: if role == ButtonRole::Card {
                    p.card_rim
                } else if hover_t > 0.1 {
                    p.border_subtle.mix(p.border_strong, hover_t)
                } else {
                    p.border_subtle
                },
            });
        }
    }

    if role == ButtonRole::Card && selected {
        cmds.push(PaintCmd::FillRoundedRect {
            rect: Rect::new(
                btn_rect.x + 2.5,
                btn_rect.y + 5.0,
                2.5,
                (btn_rect.height - 10.0).max(2.0),
            ),
            radius: 1.25,
            color: p.accent,
        });
    }

    paint_button_contents(
        cmds,
        btn_rect,
        role,
        label,
        sublabel,
        left_tag,
        icon,
        font_size,
        font_weight,
        text_align,
        selected,
        text_color,
        top,
        p,
    );

    if extra_sb_clip {
        cmds.push(PaintCmd::PopClip);
    }
}

#[allow(clippy::too_many_arguments)]
fn paint_button_contents(
    cmds: &mut Vec<PaintCmd>,
    rect: Rect,
    role: ButtonRole,
    label: &str,
    sublabel: Option<&str>,
    left_tag: Option<&str>,
    icon: Option<IconKind>,
    font_size: f32,
    font_weight: FontWeight,
    text_align: TextAlign,
    selected: bool,
    text_color: Color,
    fade_bg: Color,
    p: &Palette,
) {
    if let Some(kind) = icon {
        cmds.push(PaintCmd::Icon {
            rect,
            icon: kind,
            color: text_color,
        });
    } else if role == ButtonRole::ListRow && sublabel.is_some() {
        let pad = 10.0;
        let w = (rect.width - pad * 2.0).max(0.0);
        if let Some(sub) = sublabel {
            cmds.push(PaintCmd::Text {
                rect: Rect::new(rect.x + pad, rect.y + 4.0, w, 18.0),
                text: sub.to_string(),
                font_size: 11.5,
                weight: FontWeight::Regular,
                color: p.text_secondary,
                align: TextAlign::Left,
                fade_left: 0.0,
                fade_bg,
                ellipsis: true,
                quantized_sizes: None,
            });
        }
        cmds.push(PaintCmd::Text {
            rect: Rect::new(rect.x + pad, rect.y + 21.0, w, 22.0),
            text: label.to_string(),
            font_size,
            weight: FontWeight::Semibold,
            color: text_color,
            align: TextAlign::Left,
            fade_left: 0.0,
            fade_bg,
            ellipsis: true,
            quantized_sizes: None,
        });
    } else if let Some(tag) = left_tag {
        cmds.push(PaintCmd::Text {
            rect: Rect::new(rect.x + 8.0, rect.y, 32.0, rect.height),
            text: tag.to_string(),
            font_size: 10.0,
            weight: FontWeight::Semibold,
            color: if selected { p.accent } else { p.text_secondary },
            align: TextAlign::Left,
            fade_left: 0.0,
            fade_bg,
            ellipsis: false,
            quantized_sizes: None,
        });
        cmds.push(PaintCmd::Text {
            rect: Rect::new(
                rect.x + 40.0,
                rect.y,
                (rect.width - 48.0).max(0.0),
                rect.height,
            ),
            text: label.to_string(),
            font_size,
            weight: font_weight,
            color: text_color,
            align: TextAlign::Right,
            fade_left: 0.0,
            fade_bg,
            ellipsis: true,
            quantized_sizes: None,
        });
    } else if !label.is_empty() {
        cmds.push(PaintCmd::Text {
            rect,
            text: label.to_string(),
            font_size,
            weight: font_weight,
            color: text_color,
            align: text_align,
            fade_left: 0.0,
            fade_bg,
            ellipsis: false,
            quantized_sizes: None,
        });
    }
}

pub(crate) fn paint_traffic_lights<M>(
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
