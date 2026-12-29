//! Dialog grouping for a modal sheet in the accessibility snapshot.

use mako_core::Rect;

use crate::a11y::{A11yNode, A11yRole, fnv1a};

/// Wraps the exposed sheet nodes in a `Role::Dialog` node under the window root.
pub(crate) fn wrap_sheet_dialog(
    nodes: &mut Vec<A11yNode>,
    root_children: &mut Vec<u64>,
    bounds: Rect,
) {
    let node_id = fnv1a("sheet-dialog") | 2;
    let dialog = A11yNode {
        node_id,
        role: A11yRole::Dialog,
        label: String::new(),
        value: None,
        bounds,
        disabled: false,
        actions: Vec::new(),
        children: root_children.clone(),
        selected: false,
        character_lengths: Vec::new(),
        selection: None,
    };
    nodes.push(dialog);
    *root_children = vec![node_id];
}
