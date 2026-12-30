//! First-class horizontal slider: element, pointer/keyboard interaction and painting.

use mako_core::{Point, Rect};
use mako_theme::ThemeSpec;

use crate::MakoApp;
use crate::element::{Element, LayoutStyle};
use crate::events::{Key, KeyEvent};
use crate::paint::PaintCmd;
use crate::resolved::ResolvedKind;
use crate::runtime::UiSession;

pub(crate) const KNOB_RADIUS: f32 = 7.0;

/// A horizontal value slider (`min..max` in `step` increments).
#[derive(Debug, Clone)]
pub struct Slider<M> {
    pub id: String,
    pub label: String,
    pub tooltip: Option<String>,
    pub value: f32,
    pub min: f32,
    pub max: f32,
    pub step: f32,
    pub style: LayoutStyle,
    pub on_change: fn(f32) -> M,
}

impl<M> Element<M> {
    pub fn slider(
        id: impl Into<String>,
        label: impl Into<String>,
        value: f32,
        min: f32,
        max: f32,
        step: f32,
        on_change: fn(f32) -> M,
    ) -> Slider<M> {
        Slider {
            id: id.into(),
            label: label.into(),
            tooltip: None,
            value,
            min,
            max,
            step,
            style: LayoutStyle::default(),
            on_change,
        }
    }
}

impl<M> Slider<M> {
    pub fn style(mut self, style: LayoutStyle) -> Self {
        self.style = style;
        self
    }

    pub fn into_element(self) -> Element<M> {
        Element::Slider(self)
    }
}

pub(crate) fn quantize(value: f32, min: f32, max: f32, step: f32) -> f32 {
    if !min.is_finite() || !max.is_finite() || max <= min {
        return min;
    }
    let step = if step.is_finite() && step > 0.0 {
        step
    } else {
        1.0
    };
    let clamped = value.clamp(min, max);
    let steps = ((clamped - min) / step).round();
    (min + steps * step).clamp(min, max)
}

struct SliderInfo<M> {
    id: String,
    rect: Rect,
    value: f32,
    min: f32,
    max: f32,
    step: f32,
    on_change: fn(f32) -> M,
}

impl<A: MakoApp> UiSession<A> {
    fn slider_info(&self, id: &str) -> Option<SliderInfo<A::Message>> {
        self.resolved_tree()
            .interactive_nodes()
            .iter()
            .find_map(|node| match &node.kind {
                ResolvedKind::Slider {
                    id: slider_id,
                    value,
                    min,
                    max,
                    step,
                    on_change,
                    ..
                } if slider_id == id => Some(SliderInfo {
                    id: slider_id.clone(),
                    rect: node.rect,
                    value: *value,
                    min: *min,
                    max: *max,
                    step: *step,
                    on_change: *on_change,
                }),
                _ => None,
            })
    }

    fn slider_info_at(&self, point: Point) -> Option<SliderInfo<A::Message>> {
        self.resolved_tree()
            .interactive_nodes()
            .iter()
            .rev()
            .find_map(|node| match &node.kind {
                ResolvedKind::Slider {
                    id,
                    value,
                    min,
                    max,
                    step,
                    on_change,
                    ..
                } if node.rect.contains(point)
                    && node.scroll_clip.is_none_or(|vp| vp.contains(point)) =>
                {
                    Some(SliderInfo {
                        id: id.clone(),
                        rect: node.rect,
                        value: *value,
                        min: *min,
                        max: *max,
                        step: *step,
                        on_change: *on_change,
                    })
                }
                _ => None,
            })
    }

    fn set_slider_value(&mut self, info: &SliderInfo<A::Message>, raw: f32) -> bool {
        let next = quantize(raw, info.min, info.max, info.step);
        if (next - info.value).abs() < 0.0001 {
            return false;
        }
        self.dispatch((info.on_change)(next));
        true
    }

    /// Focuses a slider under `point`, begins a drag and updates its value.
    pub(crate) fn focus_slider_at(&mut self, point: Point) -> bool {
        let Some(info) = self.slider_info_at(point) else {
            return false;
        };
        self.finish_ime_composition();
        self.focus_id = Some(info.id.clone());
        self.pressed_slider = Some(info.id.clone());
        let raw = slider_value_at(info.rect, point.x, info.min, info.max);
        self.set_slider_value(&info, raw);
        true
    }

    /// Continues a slider drag from pointer movement. Returns true while a drag owns the pointer.
    pub(crate) fn drag_slider_to(&mut self, point: Point) -> bool {
        let Some(id) = self.pressed_slider.clone() else {
            return false;
        };
        let Some(info) = self.slider_info(&id) else {
            self.pressed_slider = None;
            return false;
        };
        let raw = slider_value_at(info.rect, point.x, info.min, info.max);
        self.set_slider_value(&info, raw);
        true
    }

    pub(crate) fn release_slider(&mut self) -> bool {
        self.pressed_slider.take().is_some()
    }

    pub(crate) fn handle_slider_key(&mut self, event: &KeyEvent) -> bool {
        let Some(focus) = self.focus_id.clone() else {
            return false;
        };
        let Some(info) = self.slider_info(&focus) else {
            return false;
        };
        if event.modifiers.ctrl || event.modifiers.alt || event.modifiers.meta {
            return false;
        }
        let step = if info.step.is_finite() && info.step > 0.0 {
            info.step
        } else {
            1.0
        };
        let target = match &event.key {
            Key::ArrowLeft | Key::ArrowDown => info.value - step,
            Key::ArrowRight | Key::ArrowUp => info.value + step,
            Key::Home => info.min,
            Key::End => info.max,
            _ => return false,
        };
        self.set_slider_value(&info, target);
        true
    }

    fn slider_id_for_a11y_node(&self, node_id: u64) -> Option<String> {
        self.resolved_tree()
            .nodes
            .iter()
            .find_map(|node| match &node.kind {
                ResolvedKind::Slider { id, .. } if crate::a11y::slider_node_id(id) == node_id => {
                    Some(id.clone())
                }
                _ => None,
            })
    }

    /// UIA `RangeValue.SetValue`.
    pub fn a11y_set_slider_value(&mut self, node_id: u64, value: f64) -> bool {
        let Some(id) = self.slider_id_for_a11y_node(node_id) else {
            return false;
        };
        let Some(info) = self.slider_info(&id) else {
            return false;
        };
        self.set_slider_value(&info, value as f32)
    }

    /// UIA `RangeValue` increment/decrement (positive steps increase).
    pub fn a11y_step_slider(&mut self, node_id: u64, steps: f64) -> bool {
        let Some(id) = self.slider_id_for_a11y_node(node_id) else {
            return false;
        };
        let Some(info) = self.slider_info(&id) else {
            return false;
        };
        let step = if info.step.is_finite() && info.step > 0.0 {
            info.step
        } else {
            1.0
        };
        self.set_slider_value(&info, info.value + steps as f32 * step)
    }
}

fn fraction(value: f32, min: f32, max: f32) -> f32 {
    if max <= min {
        0.0
    } else {
        ((value - min) / (max - min)).clamp(0.0, 1.0)
    }
}

fn slider_value_at(rect: Rect, x: f32, min: f32, max: f32) -> f32 {
    let usable = (rect.width - KNOB_RADIUS * 2.0).max(1.0);
    let fraction = ((x - rect.x - KNOB_RADIUS) / usable).clamp(0.0, 1.0);
    min + fraction * (max - min)
}

pub(crate) fn paint_slider(
    cmds: &mut Vec<PaintCmd>,
    rect: Rect,
    value: f32,
    min: f32,
    max: f32,
    focused: bool,
    theme: &ThemeSpec,
) {
    let palette = &theme.palette;
    let cy = rect.y + rect.height * 0.5;
    let track = Rect::new(
        rect.x + KNOB_RADIUS,
        cy - 2.0,
        (rect.width - KNOB_RADIUS * 2.0).max(1.0),
        4.0,
    );
    cmds.push(PaintCmd::FillRoundedRect {
        rect: track,
        radius: 2.0,
        color: palette.border_subtle,
    });
    let fill = fraction(value, min, max);
    if fill > 0.0 {
        cmds.push(PaintCmd::FillRoundedRect {
            rect: Rect::new(track.x, track.y, track.width * fill, track.height),
            radius: 2.0,
            color: palette.accent,
        });
    }
    let knob = Rect::new(
        track.x + track.width * fill - KNOB_RADIUS,
        cy - KNOB_RADIUS,
        KNOB_RADIUS * 2.0,
        KNOB_RADIUS * 2.0,
    );
    cmds.push(PaintCmd::FillRoundedRect {
        rect: knob,
        radius: KNOB_RADIUS,
        color: palette.card_bg,
    });
    cmds.push(PaintCmd::StrokeRoundedRect {
        rect: knob,
        radius: KNOB_RADIUS,
        width: if focused { 2.0 } else { 1.0 },
        color: if focused {
            palette.accent
        } else {
            palette.border_strong
        },
    });
}
