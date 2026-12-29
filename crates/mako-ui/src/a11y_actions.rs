//! UIA-style actions for buttons, text fields and sliders.

use crate::MakoApp;
use crate::a11y::{A11yAction, button_node_id, slider_node_id, text_input_node_id, visible};
use crate::resolved::ResolvedKind;
use crate::runtime::UiSession;

impl<A: MakoApp> UiSession<A> {
    pub(crate) fn activate_focused_button(&mut self) -> bool {
        let Some(focus) = self.focus_id.clone() else {
            return false;
        };
        let message = self.resolved_tree().nodes.iter().find_map(|node| {
            let ResolvedKind::Button {
                id,
                disabled,
                opens_menu,
                on_press,
                ..
            } = &node.kind
            else {
                return None;
            };
            if id != &focus
                || *disabled
                || opens_menu.is_some()
                || !visible(node, self.resolved_tree())
            {
                return None;
            }
            Some(on_press.clone())
        });
        let Some(message) = message else {
            return false;
        };
        self.dispatch(message);
        true
    }

    /// Performs a UIA-style action against a node id. Returns whether anything changed.
    pub fn perform_a11y_action(&mut self, node_id: u64, action: A11yAction) -> bool {
        let target = self.resolved_tree().nodes.iter().find_map(|node| {
            let ResolvedKind::Button {
                id,
                disabled,
                opens_menu,
                on_press,
                ..
            } = &node.kind
            else {
                return None;
            };
            (button_node_id(id) == node_id
                && !*disabled
                && opens_menu.is_none()
                && visible(node, self.resolved_tree()))
            .then(|| (id.clone(), on_press.clone()))
        });
        if let Some((id, message)) = target {
            return match action {
                A11yAction::Click => {
                    self.dispatch(message);
                    true
                }
                A11yAction::Focus => {
                    self.finish_ime_composition();
                    self.focus_id = Some(id);
                    self.sync_text_edit_with_focus();
                    true
                }
                _ => false,
            };
        }
        let field = self
            .resolved_tree()
            .nodes
            .iter()
            .find_map(|node| match &node.kind {
                ResolvedKind::TextField { id, .. } if text_input_node_id(id) == node_id => {
                    Some(id.clone())
                }
                _ => None,
            });
        if let Some(id) = field {
            if !matches!(action, A11yAction::Click | A11yAction::Focus) {
                return false;
            }
            self.finish_ime_composition();
            self.focus_id = Some(id);
            self.sync_text_edit_with_focus();
            return true;
        }
        let slider = self
            .resolved_tree()
            .nodes
            .iter()
            .find_map(|node| match &node.kind {
                ResolvedKind::Slider { id, .. } if slider_node_id(id) == node_id => {
                    Some(id.clone())
                }
                _ => None,
            });
        let Some(id) = slider else {
            return false;
        };
        if !matches!(action, A11yAction::Click | A11yAction::Focus) {
            return false;
        }
        self.finish_ime_composition();
        self.focus_id = Some(id);
        self.sync_text_edit_with_focus();
        true
    }
}
