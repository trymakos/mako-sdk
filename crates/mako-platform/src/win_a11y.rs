//! AccessKit adapter for the layered Windows host.
//!
//! The UI thread owns the adapter and the queue; UIA action requests arrive on a foreign thread
//! and are posted back to the UI thread as `WM_APP_A11Y`.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use accesskit::{ActionHandler, ActionRequest, ActivationHandler, TreeUpdate};
use accesskit_windows::{HWND as AkHwnd, QueuedEvents, SubclassingAdapter};
use mako_ui::{A11ySnapshot, MakoApp, UiSession};
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW;

use crate::a11y_tree::{apply_action, build_update};

/// Private message that wakes the UI thread for an accessibility action or tree sync.
pub(crate) const WM_APP_A11Y: u32 = 0x8000 + 0x5A;

struct HostActivation {
    tree: Rc<RefCell<Option<TreeUpdate>>>,
    active: Rc<Cell<bool>>,
}

impl ActivationHandler for HostActivation {
    fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
        self.active.set(true);
        self.tree.borrow().clone()
    }
}

struct HostActions {
    queue: Arc<Mutex<Vec<ActionRequest>>>,
    hwnd: isize,
}

impl ActionHandler for HostActions {
    fn do_action(&mut self, request: ActionRequest) {
        {
            let mut queue = self
                .queue
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            queue.push(request);
        }
        // SAFETY: Posts a private message to our own top-level window from any thread.
        unsafe {
            PostMessageW(self.hwnd as HWND, WM_APP_A11Y, 0, 0);
        }
    }
}

struct A11yState {
    adapter: SubclassingAdapter,
    queue: Arc<Mutex<Vec<ActionRequest>>>,
    cached: Rc<RefCell<Option<TreeUpdate>>>,
    active: Rc<Cell<bool>>,
    last: Option<(A11ySnapshot, f32, f32)>,
}

thread_local! {
    static A11Y: RefCell<Option<A11yState>> = const { RefCell::new(None) };
}

/// Installs AccessKit on `hwnd`. Must run before the window is shown for the first time.
pub(crate) fn install<A: MakoApp>(
    hwnd: HWND,
    session: &UiSession<A>,
    scale: f32,
    shadow_margin: f32,
) {
    let initial = session.accessibility_snapshot();
    let initial_update = build_update(&initial, scale, shadow_margin);
    let cached = Rc::new(RefCell::new(Some(initial_update)));
    let active = Rc::new(Cell::new(false));
    let queue = Arc::new(Mutex::new(Vec::new()));
    let adapter = SubclassingAdapter::new(
        AkHwnd(hwnd),
        HostActivation {
            tree: Rc::clone(&cached),
            active: Rc::clone(&active),
        },
        HostActions {
            queue: Arc::clone(&queue),
            hwnd: hwnd as isize,
        },
    );
    A11Y.with(|slot| {
        let mut slot = slot.borrow_mut();
        if slot.is_none() {
            *slot = Some(A11yState {
                adapter,
                queue,
                cached,
                active,
                last: Some((initial, scale, shadow_margin)),
            });
        }
    });
}

/// Drops the adapter and cached tree. Call after the message loop, before freeing host state.
pub(crate) fn shutdown() {
    A11Y.with(|slot| {
        let _ = slot.borrow_mut().take();
    });
}

/// Publishes the latest snapshot when the semantic tree or DPI transform changed.
pub(crate) fn sync<A: MakoApp>(session: &UiSession<A>, scale: f32, shadow_margin: f32) {
    let snapshot = session.accessibility_snapshot();
    let events: Option<QueuedEvents> = A11Y.with(|slot| {
        let mut slot = slot.borrow_mut();
        let state = slot.as_mut()?;
        if let Some((last, last_scale, last_margin)) = &state.last
            && last == &snapshot
            && *last_scale == scale
            && *last_margin == shadow_margin
        {
            return None;
        }
        let update = build_update(&snapshot, scale, shadow_margin);
        *state.cached.borrow_mut() = Some(update);
        state.last = Some((snapshot, scale, shadow_margin));
        if !state.active.get() {
            return None;
        }
        let cached = Rc::clone(&state.cached);
        state
            .adapter
            .update_if_active(|| cached.borrow().clone().expect("cached accessibility tree"))
    });
    if let Some(events) = events {
        events.raise();
    }
}

/// Drains queued UIA requests on the UI thread. Returns true when a request changed the UI.
pub(crate) fn drain_actions<A: MakoApp>(session: &mut UiSession<A>, hwnd: HWND) -> bool {
    let queue = A11Y.with(|slot| slot.borrow().as_ref().map(|state| Arc::clone(&state.queue)));
    let Some(queue) = queue else {
        return false;
    };
    let requests = {
        let mut queue = queue
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        std::mem::take(&mut *queue)
    };
    let mut changed = false;
    for request in requests {
        changed |= apply_action(session, request, || {
            // SAFETY: Runs on our UI thread and gives keyboard focus to our own window.
            unsafe {
                SetFocus(hwnd);
            }
        });
    }
    changed
}
