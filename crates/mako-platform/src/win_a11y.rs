//! AccessKit adapter for the layered Windows host.
//!
//! The UI thread owns the adapter and the queue; UIA action requests arrive on a foreign thread
//! and are posted back to the UI thread as `WM_APP_A11Y`.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use accesskit::{
    Action, ActionData, ActionHandler, ActionRequest, ActivationHandler, Node, NodeId,
    Rect as AkRect, Role, TextPosition, TextSelection, Toggled, TreeId, TreeInfo, TreeUpdate,
};
use accesskit_windows::{HWND as AkHwnd, QueuedEvents, SubclassingAdapter};
use mako_core::Size;
use mako_ui::{
    A11Y_ROOT_NODE_ID, A11yAction, A11yNode, A11yRole, A11ySnapshot, MakoApp, UiSession,
};
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW;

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
        match request.action {
            Action::Click => {
                changed |= session.perform_a11y_action(request.target_node.0, A11yAction::Click);
            }
            Action::Focus => {
                // SAFETY: Runs on our UI thread and gives keyboard focus to our own window.
                unsafe {
                    SetFocus(hwnd);
                }
                changed |= session.perform_a11y_action(request.target_node.0, A11yAction::Focus);
            }
            Action::SetValue => match request.data {
                Some(ActionData::Value(value)) => {
                    changed |= session.a11y_set_value(request.target_node.0, value.as_ref());
                }
                Some(ActionData::NumericValue(value)) => {
                    changed |= session.a11y_set_slider_value(request.target_node.0, value);
                }
                _ => {}
            },
            Action::Increment => {
                changed |= session.a11y_step_slider(request.target_node.0, 1.0);
            }
            Action::Decrement => {
                changed |= session.a11y_step_slider(request.target_node.0, -1.0);
            }
            Action::SetTextSelection => {
                if let Some(ActionData::SetTextSelection(selection)) = request.data {
                    changed |= session.a11y_set_text_selection(
                        request.target_node.0,
                        selection.anchor.character_index,
                        selection.focus.character_index,
                    );
                }
            }
            _ => {}
        }
    }
    changed
}

fn bounds_for(node: &A11yNode, window_size: Size, scale: f32, shadow_margin: f32) -> AkRect {
    let (left, top, right, bottom) = if node.role == A11yRole::Window {
        (
            0.0,
            0.0,
            (window_size.width + shadow_margin * 2.0) * scale,
            (window_size.height + shadow_margin * 2.0) * scale,
        )
    } else {
        let r = node.bounds;
        (
            (r.x + shadow_margin) * scale,
            (r.y + shadow_margin) * scale,
            (r.right() + shadow_margin) * scale,
            (r.bottom() + shadow_margin) * scale,
        )
    };
    AkRect {
        x0: f64::from(left),
        y0: f64::from(top),
        x1: f64::from(right),
        y1: f64::from(bottom),
    }
}

fn build_update(snapshot: &A11ySnapshot, scale: f32, shadow_margin: f32) -> TreeUpdate {
    let mut nodes = Vec::with_capacity(snapshot.nodes.len());
    for node in &snapshot.nodes {
        let role = match node.role {
            A11yRole::Window => Role::Window,
            A11yRole::Label => Role::Label,
            A11yRole::Button => Role::Button,
            A11yRole::Tab => Role::Tab,
            A11yRole::List => Role::List,
            A11yRole::ListItem => Role::ListItem,
            A11yRole::Dialog => Role::Dialog,
            A11yRole::Table => Role::Table,
            A11yRole::Row => Role::Row,
            A11yRole::Cell => Role::Cell,
            A11yRole::ColumnHeader => Role::ColumnHeader,
            A11yRole::Slider => Role::Slider,
            A11yRole::Switch => Role::Switch,
            A11yRole::RadioButton => Role::RadioButton,
            A11yRole::TextInput => Role::TextInput,
            A11yRole::TextRun => Role::TextRun,
        };
        let mut ak_node = Node::new(role);
        match node.role {
            A11yRole::Label => {
                if let Some(value) = &node.value {
                    ak_node.set_value(value.as_str());
                }
            }
            A11yRole::Window
            | A11yRole::Button
            | A11yRole::Tab
            | A11yRole::Slider
            | A11yRole::Switch
            | A11yRole::RadioButton
            | A11yRole::ListItem
            | A11yRole::Cell
            | A11yRole::ColumnHeader => ak_node.set_label(node.label.as_str()),
            A11yRole::List => {}
            A11yRole::Dialog => {}
            A11yRole::Table | A11yRole::Row => {}
            A11yRole::TextInput => {
                ak_node.set_label(node.label.as_str());
                if let Some(value) = &node.value {
                    ak_node.set_value(value.as_str());
                }
                if let Some((anchor, focus)) = node.selection
                    && let Some(run) = node.children.first()
                {
                    ak_node.set_text_selection(TextSelection {
                        anchor: TextPosition {
                            node: NodeId(*run),
                            character_index: anchor,
                        },
                        focus: TextPosition {
                            node: NodeId(*run),
                            character_index: focus,
                        },
                    });
                }
            }
            A11yRole::TextRun => {
                if let Some(value) = &node.value {
                    ak_node.set_value(value.as_str());
                }
                if !node.character_lengths.is_empty() {
                    ak_node.set_character_lengths(node.character_lengths.clone());
                }
            }
        }
        if node.disabled {
            ak_node.set_disabled();
        }
        if matches!(role, Role::Tab | Role::ListItem) {
            ak_node.set_selected(node.selected);
        }
        if let Some((_, on)) = snapshot.toggles.iter().find(|(id, _)| *id == node.node_id) {
            ak_node.set_toggled(if *on { Toggled::True } else { Toggled::False });
        }
        if let Some(numeric) = snapshot
            .numeric_ranges
            .iter()
            .find(|(id, _)| *id == node.node_id)
            .map(|(_, numeric)| *numeric)
        {
            ak_node.set_numeric_value(numeric.value);
            ak_node.set_min_numeric_value(numeric.min);
            ak_node.set_max_numeric_value(numeric.max);
            ak_node.set_numeric_value_step(numeric.step);
        }
        if let Some((_, description)) = snapshot
            .descriptions
            .iter()
            .find(|(id, _)| *id == node.node_id)
        {
            ak_node.set_description(description.as_str());
        }
        ak_node.set_bounds(bounds_for(node, snapshot.window_size, scale, shadow_margin));
        if !node.children.is_empty() {
            ak_node.set_children(
                node.children
                    .iter()
                    .map(|id| NodeId(*id))
                    .collect::<Vec<_>>(),
            );
        }
        for action in &node.actions {
            ak_node.add_action(match action {
                A11yAction::Click => Action::Click,
                A11yAction::Focus => Action::Focus,
                A11yAction::SetValue => Action::SetValue,
                A11yAction::SetTextSelection => Action::SetTextSelection,
                A11yAction::Increment => Action::Increment,
                A11yAction::Decrement => Action::Decrement,
            });
        }
        nodes.push((NodeId(node.node_id), ak_node));
    }
    TreeUpdate {
        nodes,
        tree: Some(TreeInfo::new(NodeId(A11Y_ROOT_NODE_ID))),
        tree_id: TreeId::ROOT,
        focus: NodeId(snapshot.focus),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mako_core::Rect;

    #[test]
    fn bounds_include_shadow_margin_and_dpi() {
        let node = A11yNode {
            node_id: 2,
            role: A11yRole::Button,
            label: "Button".into(),
            value: None,
            bounds: Rect::new(10.0, 20.0, 100.0, 30.0),
            disabled: false,
            actions: vec![],
            children: vec![],
            selected: false,
            character_lengths: vec![],
            selection: None,
        };
        let bounds = bounds_for(&node, Size::new(232.0, 378.0), 1.5, 20.0);
        assert_eq!(
            (bounds.x0, bounds.y0, bounds.x1, bounds.y1),
            (45.0, 60.0, 195.0, 105.0)
        );

        let root = A11yNode {
            node_id: A11Y_ROOT_NODE_ID,
            role: A11yRole::Window,
            label: "Window".into(),
            value: None,
            bounds: Rect::ZERO,
            disabled: false,
            actions: vec![],
            children: vec![],
            selected: false,
            character_lengths: vec![],
            selection: None,
        };
        let bounds = bounds_for(&root, Size::new(232.0, 378.0), 1.5, 20.0);
        assert_eq!(
            (bounds.x0, bounds.y0, bounds.x1, bounds.y1),
            (0.0, 0.0, 408.0, 627.0)
        );
    }
}
