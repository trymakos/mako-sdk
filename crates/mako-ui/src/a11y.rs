//! Pure accessibility snapshot and keyboard-focus model.
//!
//! Platform adapters translate this snapshot into AccessKit/Win32 nodes. The SDK keeps the
//! semantic model separate so headless tests can inspect roles, names, bounds, focus and actions.

use std::collections::HashSet;

use mako_core::{Rect, Size};
use mako_theme::ButtonRole;

use crate::MakoApp;
use crate::resolved::{ResolvedKind, ResolvedNode, ResolvedTree};
use crate::runtime::UiSession;
use crate::text_field::{FieldEditView, char_len};

/// Stable root node id (AccessKit's `NodeId(1)` convention).
pub const A11Y_ROOT_NODE_ID: u64 = 1;

/// Semantic role exposed to assistive technology.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum A11yRole {
    Window,
    Label,
    Button,
    Tab,
    TextInput,
    TextRun,
}

/// Action accepted by an accessibility node.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum A11yAction {
    Click,
    Focus,
    SetValue,
    SetTextSelection,
}

/// One node in an accessibility snapshot. `bounds` are body DIPs excluding the shadow margin;
/// the platform adapter converts them to physical client pixels.
#[derive(Debug, Clone, PartialEq)]
pub struct A11yNode {
    pub node_id: u64,
    pub role: A11yRole,
    pub label: String,
    pub value: Option<String>,
    pub bounds: Rect,
    pub disabled: bool,
    pub actions: Vec<A11yAction>,
    pub children: Vec<u64>,
    pub selected: bool,
    pub character_lengths: Vec<u8>,
    pub selection: Option<(usize, usize)>,
}

/// Full accessibility snapshot of the current frame.
#[derive(Debug, Clone, PartialEq)]
pub struct A11ySnapshot {
    pub title: String,
    pub window_size: Size,
    /// The focused node, or the root when no exposed control has focus.
    pub focus: u64,
    /// Root first, followed by exposed descendants.
    pub nodes: Vec<A11yNode>,
}

fn fnv1a(text: &str) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for byte in text.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

fn button_node_id(id: &str) -> u64 {
    fnv1a(&format!("button:{id}")) | 2
}

pub(crate) fn text_input_node_id(id: &str) -> u64 {
    fnv1a(&format!("text-input:{id}")) | 2
}

fn text_run_node_id(id: &str) -> u64 {
    fnv1a(&format!("text-run:{id}")) | 2
}

fn label_node_id(id: Option<&str>, index: usize, text: &str) -> u64 {
    match id {
        Some(id) => fnv1a(&format!("label:{id}")) | 2,
        None => fnv1a(&format!("label:{index}:{text}")) | 2,
    }
}

fn laid_out<M>(node: &ResolvedNode<M>) -> bool {
    node.rect.width > 0.0 && node.rect.height > 0.0
}

fn visible<M>(node: &ResolvedNode<M>, tree: &ResolvedTree<M>) -> bool {
    if !node.in_sidebar_body {
        return true;
    }
    let Some(vp) = tree.sidebar_viewport else {
        return true;
    };
    node.rect.bottom() >= vp.y - 2.0 && node.rect.y <= vp.bottom() + 2.0
}

fn button_is_exposed<M>(node: &ResolvedNode<M>, tree: &ResolvedTree<M>, opens_menu: bool) -> bool {
    !opens_menu && laid_out(node) && visible(node, tree)
}

fn button_accessible_name(label: &str, sublabel: Option<&str>, left_tag: Option<&str>) -> String {
    let mut parts = Vec::new();
    if let Some(tag) = left_tag {
        parts.push(tag);
    }
    if !label.is_empty() {
        parts.push(label);
    }
    if let Some(sub) = sublabel {
        parts.push(sub);
    }
    parts.join(", ")
}

pub(crate) fn build_snapshot<M: Clone>(
    tree: &ResolvedTree<M>,
    title: &str,
    window_size: Size,
    focused: Option<&str>,
    field_edit: Option<FieldEditView<'_>>,
) -> A11ySnapshot {
    let mut nodes = Vec::new();
    let mut children = Vec::new();
    let mut seen = HashSet::new();

    for (index, node) in tree.nodes.iter().enumerate() {
        match &node.kind {
            ResolvedKind::Button {
                id,
                label,
                sublabel,
                left_tag,
                role,
                selected,
                disabled,
                opens_menu,
                ..
            } => {
                if !button_is_exposed(node, tree, opens_menu.is_some()) {
                    continue;
                }
                let node_id = button_node_id(id);
                if !seen.insert(node_id) {
                    continue;
                }
                let actions = if *disabled {
                    Vec::new()
                } else {
                    vec![A11yAction::Click, A11yAction::Focus]
                };
                nodes.push(A11yNode {
                    node_id,
                    role: if *role == ButtonRole::ListRow {
                        A11yRole::Tab
                    } else {
                        A11yRole::Button
                    },
                    label: button_accessible_name(label, sublabel.as_deref(), left_tag.as_deref()),
                    value: None,
                    bounds: node.rect,
                    disabled: *disabled,
                    actions,
                    children: Vec::new(),
                    selected: *selected,
                    character_lengths: Vec::new(),
                    selection: None,
                });
                children.push(node_id);
            }
            ResolvedKind::TextField {
                id,
                value,
                placeholder,
                ..
            } => {
                if !laid_out(node) || !visible(node, tree) {
                    continue;
                }
                let input_id = text_input_node_id(id);
                let run_id = text_run_node_id(id);
                if !seen.insert(input_id) || !seen.insert(run_id) {
                    continue;
                }
                let lengths = value.chars().map(|ch| ch.len_utf8() as u8).collect();
                let selection = field_edit.filter(|edit| edit.field_id == id).map(|edit| {
                    let len = char_len(value);
                    (edit.anchor.min(len), edit.caret.min(len))
                });
                nodes.push(A11yNode {
                    node_id: input_id,
                    role: A11yRole::TextInput,
                    label: if placeholder.is_empty() {
                        id.clone()
                    } else {
                        placeholder.clone()
                    },
                    value: Some(value.clone()),
                    bounds: node.rect,
                    disabled: false,
                    actions: vec![
                        A11yAction::Focus,
                        A11yAction::SetValue,
                        A11yAction::SetTextSelection,
                    ],
                    children: vec![run_id],
                    selected: false,
                    character_lengths: Vec::new(),
                    selection,
                });
                nodes.push(A11yNode {
                    node_id: run_id,
                    role: A11yRole::TextRun,
                    label: String::new(),
                    value: Some(value.clone()),
                    bounds: node.rect,
                    disabled: false,
                    actions: Vec::new(),
                    children: Vec::new(),
                    selected: false,
                    character_lengths: lengths,
                    selection: None,
                });
                children.push(input_id);
            }
            ResolvedKind::Label { id, text, .. } => {
                if text.is_empty() || !laid_out(node) || !visible(node, tree) {
                    continue;
                }
                let node_id = label_node_id(id.as_deref(), index, text);
                if !seen.insert(node_id) {
                    continue;
                }
                nodes.push(A11yNode {
                    node_id,
                    role: A11yRole::Label,
                    label: text.clone(),
                    value: Some(text.clone()),
                    bounds: node.rect,
                    disabled: false,
                    actions: Vec::new(),
                    children: Vec::new(),
                    selected: false,
                    character_lengths: Vec::new(),
                    selection: None,
                });
                children.push(node_id);
            }
            _ => {}
        }
    }

    let root_id = A11Y_ROOT_NODE_ID;
    let root = A11yNode {
        node_id: root_id,
        role: A11yRole::Window,
        label: title.to_string(),
        value: None,
        bounds: Rect::new(0.0, 0.0, window_size.width, window_size.height),
        disabled: false,
        actions: Vec::new(),
        children: children.clone(),
        selected: false,
        character_lengths: Vec::new(),
        selection: None,
    };
    let focus = focused
        .and_then(|id| {
            let button = button_node_id(id);
            if children.contains(&button) {
                return Some(button);
            }
            let input = text_input_node_id(id);
            children.contains(&input).then_some(input)
        })
        .unwrap_or(root_id);
    let mut all = Vec::with_capacity(nodes.len() + 1);
    all.push(root);
    all.extend(nodes);
    A11ySnapshot {
        title: title.to_string(),
        window_size,
        focus,
        nodes: all,
    }
}

impl<A: MakoApp> UiSession<A> {
    /// Returns the accessibility snapshot for the current frame.
    pub fn accessibility_snapshot(&self) -> A11ySnapshot {
        build_snapshot(
            self.resolved_tree(),
            &self.title(),
            self.window_size(),
            self.focus_id.as_deref(),
            self.field_edit_view(),
        )
    }

    /// The button id that currently owns keyboard focus, if any.
    pub fn focus_id(&self) -> Option<&str> {
        self.focus_id.as_deref()
    }

    pub(crate) fn focusable_ids(&self) -> Vec<String> {
        let tree = self.resolved_tree();
        let mut ids = Vec::new();
        for node in &tree.nodes {
            let id = match &node.kind {
                ResolvedKind::Button {
                    id,
                    disabled,
                    opens_menu,
                    ..
                } => {
                    if *disabled || !button_is_exposed(node, tree, opens_menu.is_some()) {
                        continue;
                    }
                    id
                }
                ResolvedKind::TextField { id, .. } if laid_out(node) && visible(node, tree) => id,
                _ => continue,
            };
            if ids.iter().any(|seen| seen == id) {
                continue;
            }
            ids.push(id.clone());
        }
        ids
    }

    pub(crate) fn prune_focus(&mut self) {
        if let Some(focus) = self.focus_id.clone()
            && !self.focusable_ids().iter().any(|id| id == &focus)
        {
            self.focus_id = None;
        }
        self.sync_text_edit_with_focus();
    }

    /// Moves keyboard focus to the next/previous focusable control and returns whether focus is set.
    pub(crate) fn move_focus(&mut self, forward: bool) -> bool {
        self.finish_ime_composition();
        let ids = self.focusable_ids();
        if ids.is_empty() {
            return false;
        }
        let current = self
            .focus_id
            .as_deref()
            .and_then(|focus| ids.iter().position(|id| id == focus));
        let next = match current {
            Some(index) => {
                let delta = if forward { 1 } else { -1 };
                (index as isize + delta).rem_euclid(ids.len() as isize) as usize
            }
            None if forward => 0,
            None => ids.len() - 1,
        };
        self.focus_id = Some(ids[next].clone());
        self.sync_text_edit_with_focus();
        true
    }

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
        let Some(id) = field else {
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
