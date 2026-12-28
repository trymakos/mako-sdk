use std::time::{Duration, Instant};

/// Delay after startup before returning transient init heap pages to the OS.
pub const STARTUP_TRIM_DELAY: Duration = Duration::from_millis(500);
/// Delay after the last presented frame before dropping the staging DIB and font cache to 0 bytes.
pub const IDLE_RELEASE_DELAY: Duration = Duration::from_millis(2000);

/// Pure state machine deciding when to release framebuffer/font caches and trim OS memory.
#[derive(Debug, Clone)]
pub struct IdleMemoryPolicy {
    dib_alive: bool,
    minimized: bool,
    animating: bool,
    startup_trim_done: bool,
    started_at: Instant,
    idle_since: Option<Instant>,
}

impl IdleMemoryPolicy {
    pub fn new(now: Instant) -> Self {
        Self {
            dib_alive: false,
            minimized: false,
            animating: false,
            startup_trim_done: false,
            started_at: now,
            idle_since: Some(now),
        }
    }

    pub fn set_animating(&mut self, animating: bool, now: Instant) {
        if self.animating && !animating {
            self.idle_since = Some(now);
        }
        self.animating = animating;
    }

    pub fn is_animating(&self) -> bool {
        self.animating
    }

    pub fn mark_frame_presented(&mut self, now: Instant) {
        self.dib_alive = true;
        self.idle_since = Some(now);
    }

    pub fn mark_dib_released(&mut self) {
        self.dib_alive = false;
        self.idle_since = None;
    }

    pub fn mark_startup_trim_done(&mut self) {
        self.startup_trim_done = true;
    }

    pub fn set_minimized(&mut self, minimized: bool) {
        self.minimized = minimized;
    }

    pub fn is_minimized(&self) -> bool {
        self.minimized
    }

    pub fn should_startup_trim(&self, now: Instant) -> bool {
        !self.startup_trim_done
            && now.saturating_duration_since(self.started_at) >= STARTUP_TRIM_DELAY
    }

    pub fn should_release_dib(&self, now: Instant) -> bool {
        if !self.dib_alive || self.animating {
            return false;
        }
        if self.minimized {
            return true;
        }
        self.idle_since
            .is_some_and(|since| now.saturating_duration_since(since) >= IDLE_RELEASE_DELAY)
    }

    /// Next wake deadline needed while idle (`None` means block indefinitely at 0% CPU).
    pub fn next_deadline(&self) -> Option<Instant> {
        if self.animating {
            return None;
        }
        let mut deadline: Option<Instant> = None;
        if !self.startup_trim_done {
            deadline = Some(self.started_at + STARTUP_TRIM_DELAY);
        }
        if self.dib_alive
            && let Some(since) = self.idle_since
        {
            let idle_at = since + IDLE_RELEASE_DELAY;
            deadline = Some(deadline.map_or(idle_at, |cur| cur.min(idle_at)));
        }
        deadline
    }
}
