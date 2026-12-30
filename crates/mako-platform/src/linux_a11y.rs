//! AccessKit AT-SPI/winit adapter bridge for the Linux host.

use accesskit_winit::{Adapter, Event as AccessKitEvent, WindowEvent as AccessKitWindowEvent};
use mako_ui::{A11ySnapshot, MakoApp, UiSession};
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, EventLoopProxy};
use winit::window::Window;

use crate::a11y_tree::{apply_action, build_update};

/// Custom event loop message delivering AccessKit events onto the winit UI thread.
#[derive(Debug)]
pub(crate) enum LinuxUserEvent {
    AccessKit(AccessKitEvent),
}

impl From<AccessKitEvent> for LinuxUserEvent {
    fn from(event: AccessKitEvent) -> Self {
        Self::AccessKit(event)
    }
}

pub(crate) struct LinuxA11y {
    adapter: Adapter,
    active: bool,
    last: Option<(A11ySnapshot, f32)>,
}

impl LinuxA11y {
    /// Must be called after creating a hidden window and before calling `window.set_visible(true)`.
    pub(crate) fn new(
        event_loop: &ActiveEventLoop,
        window: &Window,
        proxy: EventLoopProxy<LinuxUserEvent>,
    ) -> Self {
        Self {
            adapter: Adapter::with_event_loop_proxy(event_loop, window, proxy),
            active: false,
            last: None,
        }
    }

    pub(crate) fn process_event(&mut self, window: &Window, event: &WindowEvent) {
        self.adapter.process_event(window, event);
    }

    pub(crate) fn handle_user_event<A: MakoApp>(
        &mut self,
        event: AccessKitEvent,
        session: &mut UiSession<A>,
        window: &Window,
    ) -> bool {
        match event.window_event {
            AccessKitWindowEvent::InitialTreeRequested => {
                self.active = true;
                self.publish(session, window.scale_factor() as f32, true);
                false
            }
            AccessKitWindowEvent::ActionRequested(request) => {
                apply_action(session, request, || window.focus_window())
            }
            AccessKitWindowEvent::AccessibilityDeactivated => {
                self.active = false;
                false
            }
        }
    }

    pub(crate) fn sync<A: MakoApp>(&mut self, session: &UiSession<A>, scale: f32) {
        if !self.active {
            return;
        }
        self.publish(session, scale, false);
    }

    fn publish<A: MakoApp>(&mut self, session: &UiSession<A>, scale: f32, force: bool) {
        let snapshot = session.accessibility_snapshot();
        if !force
            && let Some((last, last_scale)) = &self.last
            && last == &snapshot
            && *last_scale == scale
        {
            return;
        }
        let update = build_update(&snapshot, scale, 0.0);
        self.last = Some((snapshot, scale));
        self.adapter.update_if_active(|| update);
    }
}
