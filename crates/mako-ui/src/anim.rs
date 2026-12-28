use mako_core::{DampedSpring, MotionPreference, Rect, Size, SpringSpec};

use crate::resolved::{ResolvedKind, ResolvedTree};
use mako_theme::ButtonRole;

/// Active spring state for a single moving button; pruned the instant it settles.
#[derive(Debug, Clone)]
struct ButtonSpring {
    id: String,
    hover: DampedSpring,
    press: DampedSpring,
}

/// Visual snapshot of the gliding Liquid Glass highlight pill inside a sidebar.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct SidebarPillSnapshot {
    pub rect: Rect,
    pub alpha: f32,
}

/// Self-contained spring animation engine owned by `UiSession`.
///
/// Every spring settles deterministically to its exact target so idle frames emit zero work
/// and hold zero temporary button entries (`0%` CPU / `0%` GPU at idle).
#[derive(Debug, Clone)]
pub(crate) struct UiAnimator {
    pub motion: MotionPreference,
    pub sidebar_t: DampedSpring,
    pub win_w: DampedSpring,
    pub win_h: DampedSpring,
    pub scroll_y: DampedSpring,
    pub anchor_right: bool,
    initialized_size: bool,
    buttons: Vec<ButtonSpring>,
    pill_y: DampedSpring,
    pill_h: DampedSpring,
    pill_alpha: DampedSpring,
    pill_x: f32,
    pill_w: f32,
    pill_seeded: bool,
}

impl UiAnimator {
    pub fn new(motion: MotionPreference) -> Self {
        Self {
            motion,
            sidebar_t: DampedSpring::new(0.0, SpringSpec::SIDEBAR),
            win_w: DampedSpring::new(0.0, SpringSpec::WINDOW_SIZE),
            win_h: DampedSpring::new(0.0, SpringSpec::WINDOW_SIZE),
            scroll_y: DampedSpring::new(0.0, SpringSpec::SCROLL),
            anchor_right: false,
            initialized_size: false,
            buttons: Vec::new(),
            pill_y: DampedSpring::new(0.0, SpringSpec::SIDEBAR_PILL),
            pill_h: DampedSpring::new(48.0, SpringSpec::SIDEBAR_PILL),
            pill_alpha: DampedSpring::new(0.0, SpringSpec::CONTROL_HOVER),
            pill_x: 0.0,
            pill_w: 0.0,
            pill_seeded: false,
        }
    }

    pub fn set_motion(&mut self, motion: MotionPreference) {
        self.motion = motion;
        if motion == MotionPreference::Reduced {
            self.snap_all();
        }
    }

    pub fn snap_all(&mut self) {
        self.sidebar_t.snap(self.sidebar_t.target);
        self.win_w.snap(self.win_w.target);
        self.win_h.snap(self.win_h.target);
        self.scroll_y.snap(self.scroll_y.target);
        self.pill_y.snap(self.pill_y.target);
        self.pill_h.snap(self.pill_h.target);
        self.pill_alpha.snap(self.pill_alpha.target);
        self.buttons.clear();
        self.anchor_right = false;
    }

    /// Updates the sidebar open/close spring target (`0.0` closed, `1.0` open).
    pub fn set_sidebar_open(&mut self, open: bool, initialized: bool) {
        let target = if open { 1.0 } else { 0.0 };
        if !initialized || self.motion == MotionPreference::Reduced {
            self.sidebar_t.snap(target);
            self.anchor_right = false;
            return;
        }
        if (self.sidebar_t.target - target).abs() > 0.001 {
            self.sidebar_t.set_target(target);
            self.anchor_right = true;
            if !open {
                self.pill_alpha.set_target(0.0);
            }
        }
    }

    /// Updates the target window size (from natural layout) and snaps on first layout or reduced motion.
    pub fn set_target_window_size(&mut self, target: Size, snap: bool) {
        if !self.initialized_size || snap || self.motion == MotionPreference::Reduced {
            self.win_w.snap(target.width);
            self.win_h.snap(target.height);
            self.initialized_size = true;
            return;
        }
        if (self.win_w.target - target.width).abs() > 0.5
            || (self.win_h.target - target.height).abs() > 0.5
        {
            self.win_w.set_target(target.width);
            self.win_h.set_target(target.height);
        }
    }

    pub fn live_window_size(&self, fallback: Size) -> Size {
        if !self.initialized_size {
            return fallback;
        }
        Size::new(self.win_w.value.max(1.0), self.win_h.value.max(1.0))
    }

    pub fn set_scroll_target(&mut self, target: f32) -> bool {
        if self.motion == MotionPreference::Reduced {
            let changed = (self.scroll_y.value - target).abs() >= 0.25;
            self.scroll_y.snap(target);
            return changed;
        }
        let changed = (self.scroll_y.target - target).abs() >= 0.25;
        self.scroll_y.set_target(target);
        changed
    }

    pub fn clamp_scroll(&mut self, max_scroll: f32) {
        let clamped_target = self.scroll_y.target.clamp(0.0, max_scroll);
        let clamped_val = self.scroll_y.value.clamp(0.0, max_scroll);
        self.scroll_y.target = clamped_target;
        self.scroll_y.value = clamped_val;
    }

    /// Notifies button springs when hovered/pressed IDs change so transitions ease smoothly.
    pub fn sync_button_targets(
        &mut self,
        prev_hover: Option<&str>,
        next_hover: Option<&str>,
        prev_press: Option<&str>,
        next_press: Option<&str>,
    ) {
        if self.motion == MotionPreference::Reduced {
            self.buttons.clear();
            return;
        }
        for id in [prev_hover, next_hover, prev_press, next_press]
            .into_iter()
            .flatten()
        {
            let prev_h: f32 = if prev_hover == Some(id) { 1.0 } else { 0.0 };
            let next_h: f32 = if next_hover == Some(id) { 1.0 } else { 0.0 };
            let prev_p: f32 = if prev_press == Some(id) { 1.0 } else { 0.0 };
            let next_p: f32 = if next_press == Some(id) { 1.0 } else { 0.0 };
            if (prev_h - next_h).abs() < 0.001 && (prev_p - next_p).abs() < 0.001 {
                continue;
            }
            if let Some(entry) = self.buttons.iter_mut().find(|b| b.id == id) {
                entry.hover.set_target(next_h);
                entry.press.set_target(next_p);
            } else {
                let mut hover = DampedSpring::new(prev_h, SpringSpec::CONTROL_HOVER);
                hover.set_target(next_h);
                let mut press = DampedSpring::new(prev_p, SpringSpec::CONTROL_PRESS);
                press.set_target(next_p);
                self.buttons.push(ButtonSpring {
                    id: id.to_string(),
                    hover,
                    press,
                });
            }
        }
    }

    /// Smooth hover factor in `[0.0, 1.0]` for `id`.
    pub fn button_hover_t(&self, id: &str, hovered: Option<&str>) -> f32 {
        if let Some(entry) = self.buttons.iter().find(|b| b.id == id) {
            return entry.hover.value.clamp(0.0, 1.0);
        }
        if hovered == Some(id) { 1.0 } else { 0.0 }
    }

    /// Smooth press factor in `[0.0, 1.0]` for `id`.
    pub fn button_press_t(&self, id: &str, pressed: Option<&str>) -> f32 {
        if let Some(entry) = self.buttons.iter().find(|b| b.id == id) {
            return entry.press.value.clamp(0.0, 1.0);
        }
        if pressed == Some(id) { 1.0 } else { 0.0 }
    }

    /// Updates the gliding sidebar Liquid Glass pill target from hovered or selected `ListRow`.
    pub fn sync_sidebar_pill<M>(&mut self, tree: &ResolvedTree<M>, hovered: Option<&str>) {
        if tree.sidebar_viewport.is_none() || self.sidebar_t.target < 0.5 {
            self.pill_alpha.set_target(0.0);
            if self.motion == MotionPreference::Reduced {
                self.pill_alpha.snap(0.0);
            }
            return;
        }
        let mut hovered_rect = None;
        let mut selected_rect = None;
        for node in &tree.nodes {
            if !node.in_sidebar_body {
                continue;
            }
            if let ResolvedKind::Button {
                id,
                role: ButtonRole::ListRow,
                selected,
                disabled: false,
                ..
            } = &node.kind
            {
                if hovered == Some(id.as_str()) {
                    hovered_rect = Some(node.rect);
                }
                if *selected {
                    selected_rect = Some(node.rect);
                }
            }
        }
        let target = hovered_rect.or(selected_rect);
        let Some(rect) = target else {
            self.pill_alpha.set_target(0.0);
            if self.motion == MotionPreference::Reduced {
                self.pill_alpha.snap(0.0);
            }
            return;
        };
        let target_alpha = if hovered_rect.is_some() { 1.0 } else { 0.88 };
        self.pill_x = rect.x;
        self.pill_w = rect.width;
        if !self.pill_seeded
            || self.pill_alpha.value < 0.02
            || self.motion == MotionPreference::Reduced
        {
            self.pill_y.snap(rect.y);
            self.pill_h.snap(rect.height);
            self.pill_seeded = true;
        } else {
            self.pill_y.set_target(rect.y);
            self.pill_h.set_target(rect.height);
        }
        self.pill_alpha.set_target(target_alpha);
        if self.motion == MotionPreference::Reduced {
            self.pill_alpha.snap(target_alpha);
        }
    }

    /// Returns the live gliding sidebar pill rect (with subtle velocity stretch) when visible.
    pub fn sidebar_pill(&self) -> Option<SidebarPillSnapshot> {
        let alpha = self.pill_alpha.value.clamp(0.0, 1.0);
        if !self.pill_seeded || alpha < 0.02 || self.pill_w <= 1.0 {
            return None;
        }
        let stretch_y = (self.pill_y.velocity.abs() * 0.006).min(2.6);
        let squeeze_x = stretch_y * 0.35;
        let rect = Rect::new(
            self.pill_x + squeeze_x,
            self.pill_y.value - stretch_y * 0.5,
            (self.pill_w - squeeze_x * 2.0).max(2.0),
            (self.pill_h.value + stretch_y).max(2.0),
        );
        Some(SidebarPillSnapshot { rect, alpha })
    }

    pub fn is_animating(&self) -> bool {
        self.sidebar_t.is_moving()
            || self.win_w.is_moving()
            || self.win_h.is_moving()
            || self.scroll_y.is_moving()
            || self.pill_y.is_moving()
            || self.pill_h.is_moving()
            || self.pill_alpha.is_moving()
            || !self.buttons.is_empty()
    }

    /// Steps every active spring by `dt` seconds. Returns `(still_moving, needs_relayout)`.
    pub fn step(&mut self, dt: f32) -> (bool, bool) {
        let pref = self.motion;
        let sb_moved = self.sidebar_t.step(dt, pref);
        let w_moved = self.win_w.step(dt, pref);
        let h_moved = self.win_h.step(dt, pref);
        let scroll_moved = self.scroll_y.step(dt, pref);
        let py_moved = self.pill_y.step(dt, pref);
        let ph_moved = self.pill_h.step(dt, pref);
        let pa_moved = self.pill_alpha.step(dt, pref);

        let mut btn_moved = false;
        self.buttons.retain_mut(|b| {
            let hm = b.hover.step(dt, pref);
            let pm = b.press.step(dt, pref);
            btn_moved |= hm || pm;
            hm || pm
        });

        if !self.sidebar_t.is_moving() && !self.win_w.is_moving() {
            self.anchor_right = false;
        }

        let needs_relayout = sb_moved || scroll_moved;
        let still = sb_moved
            || w_moved
            || h_moved
            || scroll_moved
            || py_moved
            || ph_moved
            || pa_moved
            || btn_moved
            || self.is_animating();
        (still, needs_relayout)
    }
}
