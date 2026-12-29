use mako_core::{Color, ColorMode, DampedSpring, MotionPreference, Rect, Size, SpringSpec};
use mako_theme::{MaterialStyle, ThemeSpec};

use crate::events::{FontWeight, IconKind, MenuItem};
use crate::paint::{PaintCmd, PaintList, TextAlign};
use crate::resolved::MenuGeometry;

/// Spring-driven Liquid Glass morph & gliding hover-pill animator for floating popup menus.
#[derive(Debug, Clone)]
pub struct PopupAnim {
    motion: MotionPreference,
    open_h: DampedSpring,
    open_w: DampedSpring,
    pill_y: DampedSpring,
    pill_h: DampedSpring,
    pill_alpha: DampedSpring,
    pill_seeded: bool,
}

impl PopupAnim {
    pub fn new(motion: MotionPreference) -> Self {
        let mut open_h = DampedSpring::new(0.18, SpringSpec::POPUP_MORPH);
        let mut open_w = DampedSpring::new(
            0.28,
            SpringSpec {
                stiffness: 340.0,
                zeta: 0.88,
                pos_eps: 0.003,
                vel_eps: 0.02,
            },
        );
        open_h.set_target(1.0);
        open_w.set_target(1.0);
        if motion == MotionPreference::Reduced {
            open_h.snap(1.0);
            open_w.snap(1.0);
        }
        Self {
            motion,
            open_h,
            open_w,
            pill_y: DampedSpring::new(0.0, SpringSpec::SIDEBAR_PILL),
            pill_h: DampedSpring::new(28.0, SpringSpec::SIDEBAR_PILL),
            pill_alpha: DampedSpring::new(0.0, SpringSpec::CONTROL_HOVER),
            pill_seeded: false,
        }
    }

    /// True once the droplet morph has opened far enough to accept hover/click cleanly.
    pub fn interactive(&self) -> bool {
        self.open_h.value >= 0.72
    }

    pub fn open_progress(&self) -> (f32, f32) {
        (
            self.open_w.value.clamp(0.15, 1.05),
            self.open_h.value.clamp(0.15, 1.05),
        )
    }

    pub fn set_hovered_row<M>(&mut self, geom: &MenuGeometry<M>, row: Option<usize>) {
        let Some(idx) = row else {
            self.pill_alpha.set_target(0.0);
            if self.motion == MotionPreference::Reduced {
                self.pill_alpha.snap(0.0);
            }
            return;
        };
        let Some((r, _)) = geom.rows.get(idx) else {
            return;
        };
        let local_y = r.y - geom.bounds.y;
        if !self.pill_seeded
            || self.pill_alpha.value < 0.02
            || self.motion == MotionPreference::Reduced
        {
            self.pill_y.snap(local_y);
            self.pill_h.snap(r.height);
            self.pill_seeded = true;
        } else {
            self.pill_y.set_target(local_y);
            self.pill_h.set_target(r.height);
        }
        self.pill_alpha.set_target(1.0);
        if self.motion == MotionPreference::Reduced {
            self.pill_alpha.snap(1.0);
        }
    }

    pub fn is_animating(&self) -> bool {
        self.open_h.is_moving()
            || self.open_w.is_moving()
            || self.pill_y.is_moving()
            || self.pill_h.is_moving()
            || self.pill_alpha.is_moving()
    }

    pub fn step(&mut self, dt: f32) -> bool {
        let h = self.open_h.step(dt, self.motion);
        let w = self.open_w.step(dt, self.motion);
        let py = self.pill_y.step(dt, self.motion);
        let ph = self.pill_h.step(dt, self.motion);
        let pa = self.pill_alpha.step(dt, self.motion);
        h || w || py || ph || pa || self.is_animating()
    }

    fn pill_snapshot(&self, bounds_w: f32) -> Option<(Rect, f32)> {
        let alpha = self.pill_alpha.value.clamp(0.0, 1.0);
        if !self.pill_seeded || alpha < 0.02 {
            return None;
        }
        let stretch_y = (self.pill_y.velocity.abs() * 0.005).min(2.2);
        let squeeze_x = stretch_y * 0.35;
        let rect = Rect::new(
            6.0 + squeeze_x,
            self.pill_y.value - stretch_y * 0.5,
            (bounds_w - 12.0 - squeeze_x * 2.0).max(2.0),
            (self.pill_h.value + stretch_y).max(2.0),
        );
        Some((rect, alpha))
    }
}

/// Builds a standalone `PaintList` for a floating OS Liquid Glass popup window (settled state).
pub fn build_popup_paint_list<M: Clone>(
    geom: &MenuGeometry<M>,
    theme: &ThemeSpec,
    hovered_row: Option<usize>,
) -> PaintList {
    let mut anim = PopupAnim::new(MotionPreference::Reduced);
    anim.set_hovered_row(geom, hovered_row);
    build_animated_popup_paint_list(geom, theme, hovered_row, &anim)
}

/// Builds a standalone `PaintList` for a floating OS Liquid Glass popup with live droplet morph
/// and gliding hover pill.
pub fn build_animated_popup_paint_list<M: Clone>(
    geom: &MenuGeometry<M>,
    theme: &ThemeSpec,
    hovered_row: Option<usize>,
    anim: &PopupAnim,
) -> PaintList {
    let (tw, th) = anim.open_progress();
    let full_w = geom.bounds.width;
    let full_h = geom.bounds.height;
    let cur_w = (full_w * tw).clamp(24.0, full_w);
    let cur_h = (full_h * th).clamp(20.0, full_h);
    // Anchor top-right slightly inward for natural droplet expansion from menu trigger.
    let offset_x = (full_w - cur_w) * 0.5;
    let local_bounds = Rect::new(offset_x, 0.0, cur_w, cur_h);
    let local = MenuGeometry {
        bounds: local_bounds,
        rows: geom
            .rows
            .iter()
            .map(|(r, item)| {
                let rel_y = (r.y - geom.bounds.y) * th;
                (
                    Rect::new(offset_x + 6.0, rel_y, (cur_w - 12.0).max(0.0), r.height),
                    item.clone(),
                )
            })
            .collect(),
    };
    let mut cmds = Vec::with_capacity(local.rows.len() * 4 + 12);
    let pill = if th > 0.85 {
        anim.pill_snapshot(cur_w).map(|(mut pr, a)| {
            pr.x += offset_x;
            (pr, a)
        })
    } else {
        None
    };
    let content_alpha = ((th - 0.25) / 0.75).clamp(0.0, 1.0);
    let refraction_swell = 1.0 + 0.40 * (th.clamp(0.0, 1.0) * std::f32::consts::PI).sin();
    append_popup_commands(
        &local,
        theme,
        hovered_row,
        pill,
        content_alpha,
        refraction_swell,
        true,
        &mut cmds,
    );
    PaintList {
        size: Size::new(full_w, full_h),
        commands: cmds,
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn append_popup_commands<M>(
    geom: &MenuGeometry<M>,
    theme: &ThemeSpec,
    hovered_row: Option<usize>,
    gliding_pill: Option<(Rect, f32)>,
    content_alpha: f32,
    refraction_swell: f32,
    standalone: bool,
    cmds: &mut Vec<PaintCmd>,
) {
    let p = &theme.palette;
    let dark = theme.mode == ColorMode::Dark;
    let radius = theme
        .hints
        .menu_radius
        .min(geom.bounds.width * 0.5)
        .min(geom.bounds.height * 0.5);
    let mut glass_profile = theme.glass;
    glass_profile.refraction_strength *= refraction_swell;

    if standalone {
        if theme.material == MaterialStyle::LiquidGlass {
            cmds.push(PaintCmd::GlassPanel {
                rect: geom.bounds,
                radius,
                tint: p.popup_bg,
                spec_top: p.spec_top,
                spec_bottom: p.spec_bottom,
                profile: glass_profile,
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
                profile: glass_profile,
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

    if content_alpha <= 0.02 {
        return;
    }

    cmds.push(PaintCmd::PushClip(geom.bounds));

    if let Some((pill_rect, pill_alpha)) = gliding_pill {
        let a = (f32::from(p.menu_hover_bg.a) * pill_alpha * content_alpha).round() as u8;
        if a > 0 {
            cmds.push(PaintCmd::FillRoundedRect {
                rect: pill_rect,
                radius: (radius - 5.0).max(4.0),
                color: p.menu_hover_bg.with_alpha(a),
            });
        }
    }

    let has_gutter = geom.rows.iter().any(|(_, item)| {
        matches!(
            item,
            MenuItem::Action { checked: true, .. }
                | MenuItem::Action { icon: Some(_), .. }
                | MenuItem::Submenu { icon: Some(_), .. }
        )
    });
    let text_left = if has_gutter { 26.0 } else { 10.0 };

    for (idx, (row_rect, item)) in geom.rows.iter().enumerate() {
        match item {
            MenuItem::Separator => {
                let y = row_rect.y + row_rect.height * 0.5;
                let sep_a = (f32::from(p.border_subtle.a) * content_alpha).round() as u8;
                cmds.push(PaintCmd::FillRoundedRect {
                    rect: Rect::new(row_rect.x + 8.0, y, (row_rect.width - 16.0).max(0.0), 1.0),
                    radius: 0.0,
                    color: p.border_subtle.with_alpha(sep_a),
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
                if hovered && gliding_pill.is_none() {
                    let a = (f32::from(p.menu_hover_bg.a) * content_alpha).round() as u8;
                    cmds.push(PaintCmd::FillRoundedRect {
                        rect: *row_rect,
                        radius: (radius - 5.0).max(4.0),
                        color: p.menu_hover_bg.with_alpha(a),
                    });
                }
                let base_color = if !enabled {
                    p.text_secondary
                } else if hovered {
                    p.menu_hover_text
                } else if *destructive {
                    p.destructive
                } else {
                    p.text_primary
                };
                let text_color =
                    base_color.with_alpha((f32::from(base_color.a) * content_alpha).round() as u8);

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
                    let sc_base = if hovered {
                        p.menu_hover_text
                    } else {
                        p.text_secondary
                    };
                    let sc_color =
                        sc_base.with_alpha((f32::from(sc_base.a) * content_alpha).round() as u8);
                    cmds.push(PaintCmd::Text {
                        rect: label_rect,
                        text: sc.clone(),
                        font_size: 12.0,
                        weight: FontWeight::Regular,
                        color: sc_color,
                        align: TextAlign::Right,
                        fade_left: 0.0,
                        fade_bg: p.popup_bg,
                        ellipsis: false,
                        quantized_sizes: None,
                    });
                }
            }
            MenuItem::Submenu {
                label,
                enabled,
                icon,
                ..
            } => {
                let hovered = *enabled && hovered_row == Some(idx);
                if hovered && gliding_pill.is_none() {
                    let a = (f32::from(p.menu_hover_bg.a) * content_alpha).round() as u8;
                    cmds.push(PaintCmd::FillRoundedRect {
                        rect: *row_rect,
                        radius: (radius - 5.0).max(4.0),
                        color: p.menu_hover_bg.with_alpha(a),
                    });
                }
                let base_color = if !enabled {
                    p.text_secondary
                } else if hovered {
                    p.menu_hover_text
                } else {
                    p.text_primary
                };
                let text_color =
                    base_color.with_alpha((f32::from(base_color.a) * content_alpha).round() as u8);
                if has_gutter {
                    let gutter = Rect::new(row_rect.x + 6.0, row_rect.y, 16.0, row_rect.height);
                    if let Some(kind) = icon {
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
                    (row_rect.width - text_left - 24.0).max(0.0),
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
                let chevron = Rect::new(
                    row_rect.x + text_left,
                    row_rect.y,
                    (row_rect.width - text_left - 10.0).max(0.0),
                    row_rect.height,
                );
                cmds.push(PaintCmd::Text {
                    rect: chevron,
                    text: "›".into(),
                    font_size: 14.0,
                    weight: FontWeight::Regular,
                    color: text_color,
                    align: TextAlign::Right,
                    fade_left: 0.0,
                    fade_bg: p.popup_bg,
                    ellipsis: false,
                    quantized_sizes: None,
                });
            }
        }
    }
    cmds.push(PaintCmd::PopClip);
}
