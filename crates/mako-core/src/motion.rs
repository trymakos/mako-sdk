//! Unified damped second-order springs with deterministic 0%-idle settling.

use crate::MotionPreference;

/// Parameters for a damped second-order spring (`zeta < 1.0` overshoots slightly).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpringSpec {
    pub stiffness: f32,
    pub zeta: f32,
    pub pos_eps: f32,
    pub vel_eps: f32,
}

impl SpringSpec {
    /// Viscous Liquid Glass spring for sidebar expand/collapse and mode resizes (`zeta = 0.86`).
    pub const SIDEBAR: Self = Self {
        stiffness: 420.0,
        zeta: 0.86,
        pos_eps: 0.002,
        vel_eps: 0.02,
    };

    /// Window dimension morph spring in DIPs (smooth, zero wobble).
    pub const WINDOW_SIZE: Self = Self {
        stiffness: 420.0,
        zeta: 0.88,
        pos_eps: 0.35,
        vel_eps: 2.0,
    };

    /// Hover lights up quickly and fades smoothly without swinging.
    pub const CONTROL_HOVER: Self = Self {
        stiffness: 520.0,
        zeta: 1.0,
        pos_eps: 0.004,
        vel_eps: 0.02,
    };

    /// Press is firm going down and springs back with subtle tactile give.
    pub const CONTROL_PRESS: Self = Self {
        stiffness: 900.0,
        zeta: 0.62,
        pos_eps: 0.004,
        vel_eps: 0.02,
    };

    /// Gliding sidebar & glass menu hover/selection highlight pill.
    pub const SIDEBAR_PILL: Self = Self {
        stiffness: 880.0,
        zeta: 0.978,
        pos_eps: 0.25,
        vel_eps: 2.0,
    };

    /// Floating Liquid Glass menu droplet unfurl (`zeta = 0.86`, crisp settle).
    pub const POPUP_MORPH: Self = Self {
        stiffness: 440.0,
        zeta: 0.86,
        pos_eps: 0.003,
        vel_eps: 0.02,
    };

    /// Smooth critically-damped wheel scrolling (zero rubber-band overshoot).
    pub const SCROLL: Self = Self {
        stiffness: 280.0,
        zeta: 1.0,
        pos_eps: 0.25,
        vel_eps: 1.5,
    };
}

/// One semi-implicit Euler step of a damped spring (`zeta < 1.0` overshoots).
#[inline]
pub fn spring_step(x: &mut f32, v: &mut f32, target: f32, stiffness: f32, zeta: f32, dt: f32) {
    let damping = 2.0 * zeta * stiffness.sqrt();
    *v += (stiffness * (target - *x) - damping * *v) * dt;
    *x += *v * dt;
}

/// Advances a damped spring across `dt` using `1/240s` sub-steps (clamped at `1/30s`) so it
/// stays unconditionally stable across 60 Hz, 120 Hz, 144 Hz, and 240 Hz displays.
#[inline]
pub fn spring_substep(x: &mut f32, v: &mut f32, target: f32, stiffness: f32, zeta: f32, dt: f32) {
    let mut left = dt.clamp(0.0, 1.0 / 30.0);
    while left > 0.0 {
        let h = left.min(1.0 / 240.0);
        left -= h;
        spring_step(x, v, target, stiffness, zeta, h);
    }
}

/// Self-contained 1D damped spring that snaps cleanly to `target` once settled (0% idle cost).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DampedSpring {
    pub value: f32,
    pub velocity: f32,
    pub target: f32,
    pub spec: SpringSpec,
}

impl DampedSpring {
    pub const fn new(initial: f32, spec: SpringSpec) -> Self {
        Self {
            value: initial,
            velocity: 0.0,
            target: initial,
            spec,
        }
    }

    #[inline]
    pub fn set_target(&mut self, target: f32) {
        self.target = target;
    }

    #[inline]
    pub fn snap(&mut self, value: f32) {
        self.value = value;
        self.target = value;
        self.velocity = 0.0;
    }

    #[inline]
    pub fn is_moving(&self) -> bool {
        (self.value - self.target).abs() > self.spec.pos_eps
            || self.velocity.abs() > self.spec.vel_eps
    }

    /// Advances by `dt` seconds. Returns `true` if still in motion, `false` once settled at `target`.
    pub fn step(&mut self, dt: f32, pref: MotionPreference) -> bool {
        if pref == MotionPreference::Reduced {
            let moved = (self.value - self.target).abs() > f32::EPSILON || self.velocity != 0.0;
            self.snap(self.target);
            return moved;
        }
        if !self.is_moving() {
            self.value = self.target;
            self.velocity = 0.0;
            return false;
        }
        spring_substep(
            &mut self.value,
            &mut self.velocity,
            self.target,
            self.spec.stiffness,
            self.spec.zeta,
            dt,
        );
        if !self.is_moving() {
            self.value = self.target;
            self.velocity = 0.0;
            return false;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spring_converges_deterministically_and_reaches_zero_idle_cost() {
        let mut s = DampedSpring::new(0.0, SpringSpec::SIDEBAR);
        s.set_target(1.0);
        assert!(s.is_moving());

        let mut frames = 0;
        while s.step(1.0 / 120.0, MotionPreference::Standard) {
            frames += 1;
            assert!(frames < 240, "spring failed to settle within 2s");
        }
        assert!(frames > 15, "spring settled too abruptly ({frames} frames)");
        assert!(!s.is_moving());
        assert_eq!(s.value, 1.0);
        assert_eq!(s.velocity, 0.0);
    }

    #[test]
    fn reduced_motion_snaps_immediately() {
        let mut s = DampedSpring::new(0.0, SpringSpec::SIDEBAR);
        s.set_target(1.0);
        assert!(s.step(1.0 / 120.0, MotionPreference::Reduced));
        assert_eq!(s.value, 1.0);
        assert!(!s.is_moving());
        assert!(!s.step(1.0 / 120.0, MotionPreference::Reduced));
    }

    #[test]
    fn critically_damped_scroll_has_zero_overshoot() {
        let mut s = DampedSpring::new(0.0, SpringSpec::SCROLL);
        s.set_target(120.0);
        while s.step(1.0 / 120.0, MotionPreference::Standard) {
            assert!(
                s.value <= 120.05,
                "critically damped scroll overshot target: {}",
                s.value
            );
        }
        assert_eq!(s.value, 120.0);
    }
}
