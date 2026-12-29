//! List semantics helpers for the accessibility snapshot.

use crate::a11y::{A11yNode, A11yRole, button_node_id, fnv1a, slider_node_id, text_input_node_id};
use crate::resolved::ResolvedNode;

pub(crate) fn list_a11y_node<M>(node: &ResolvedNode<M>, id: &str) -> A11yNode {
    A11yNode {
        node_id: fnv1a(&format!("list:{id}")) | 2,
        role: A11yRole::List,
        label: String::new(),
        value: None,
        bounds: node.rect,
        disabled: false,
        actions: Vec::new(),
        children: Vec::new(),
        selected: false,
        character_lengths: Vec::new(),
        selection: None,
    }
}

/// Moves list item nodes under their list container instead of the window root.
pub(crate) fn group_list_items(
    nodes: &mut [A11yNode],
    root_children: &mut Vec<u64>,
    list_nodes: &[(String, u64)],
    list_items: &[(String, u64)],
) {
    for (list_id, list_node_id) in list_nodes {
        let item_ids: Vec<u64> = list_items
            .iter()
            .filter_map(|(id, node_id)| (id == list_id).then_some(*node_id))
            .collect();
        if item_ids.is_empty() {
            continue;
        }
        if let Some(list) = nodes.iter_mut().find(|node| node.node_id == *list_node_id) {
            list.children = item_ids.clone();
        }
        root_children.retain(|node_id| !item_ids.contains(node_id));
    }
}

/// Finds the focused node id among all snapshot nodes (including nested list items).
pub(crate) fn resolve_focus(focused: Option<&str>, nodes: &[A11yNode], root_id: u64) -> u64 {
    focused
        .and_then(|id| {
            let button = button_node_id(id);
            if nodes.iter().any(|node| node.node_id == button) {
                return Some(button);
            }
            let input = text_input_node_id(id);
            if nodes.iter().any(|node| node.node_id == input) {
                return Some(input);
            }
            let slider = slider_node_id(id);
            nodes
                .iter()
                .any(|node| node.node_id == slider)
                .then_some(slider)
        })
        .unwrap_or(root_id)
}
