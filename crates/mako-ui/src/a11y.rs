//! Pure accessibility snapshot and keyboard-focus model.
//!
//! Platform adapters translate this snapshot into AccessKit/Win32 nodes. The SDK keeps the
//! semantic model separate so headless tests can inspect roles, names, bounds, focus and actions.

use std::collections::HashSet;

use mako_core::{Rect, Size};
use mako_theme::ButtonRole;

use crate::MakoApp;
use crate::a11y_labels::{button_accessible_name, label_a11y_node};
use crate::a11y_lists::{group_list_items, list_a11y_node, resolve_focus};
use crate::a11y_tables::{TableCellInfo, group_tables, table_a11y_node};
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
    List,
    ListItem,
    Dialog,
    Table,
    Row,
    Cell,
    ColumnHeader,
    Slider,
    Switch,
    RadioButton,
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
    Increment,
    Decrement,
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

/// Numeric range metadata exposed by a slider.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct A11yNumeric {
    pub value: f64,
    pub min: f64,
    pub max: f64,
    pub step: f64,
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
    /// Numeric ranges for slider nodes, keyed by node id.
    pub numeric_ranges: Vec<(u64, A11yNumeric)>,
    /// On/off state for switch nodes, keyed by node id.
    pub toggles: Vec<(u64, bool)>,
    /// Accessible descriptions (tooltips) for controls, keyed by node id.
    pub descriptions: Vec<(u64, String)>,
}

pub(crate) fn fnv1a(text: &str) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for byte in text.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

pub(crate) fn button_node_id(id: &str) -> u64 {
    fnv1a(&format!("button:{id}")) | 2
}

pub(crate) fn slider_node_id(id: &str) -> u64 {
    fnv1a(&format!("slider:{id}")) | 2
}

pub(crate) fn text_input_node_id(id: &str) -> u64 {
    fnv1a(&format!("text-input:{id}")) | 2
}

fn text_run_node_id(id: &str) -> u64 {
    fnv1a(&format!("text-run:{id}")) | 2
}

fn laid_out<M>(node: &ResolvedNode<M>) -> bool {
    node.rect.width > 0.0 && node.rect.height > 0.0
}

pub(crate) fn visible<M>(node: &ResolvedNode<M>, tree: &ResolvedTree<M>) -> bool {
    if let Some(vp) = node.scroll_clip
        && (node.rect.bottom() < vp.y - 2.0 || node.rect.y > vp.bottom() + 2.0)
    {
        return false;
    }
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
    let mut numeric_ranges = Vec::new();
    let mut toggles = Vec::new();
    let mut descriptions = Vec::new();
    let mut list_nodes: Vec<(String, u64)> = Vec::new();
    let mut list_items: Vec<(String, u64)> = Vec::new();
    let mut table_nodes: Vec<(String, u64)> = Vec::new();
    let mut table_cells: Vec<TableCellInfo> = Vec::new();

    for (index, node) in tree.nodes.iter().enumerate() {
        if tree
            .sheet
            .as_ref()
            .is_some_and(|sheet| index < sheet.first_node)
        {
            continue;
        }
        match &node.kind {
            ResolvedKind::Button {
                id,
                label,
                sublabel,
                left_tag,
                role,
                toggle,
                choice,
                list_item,
                tooltip,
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
                if let Some(text) = tooltip {
                    descriptions.push((node_id, text.clone()));
                }
                let actions = if *disabled {
                    Vec::new()
                } else {
                    vec![A11yAction::Click, A11yAction::Focus]
                };
                let role_kind = if let Some(on) = toggle {
                    toggles.push((node_id, *on));
                    A11yRole::Switch
                } else if let Some(on) = choice {
                    toggles.push((node_id, *on));
                    A11yRole::RadioButton
                } else if let Some(meta) = list_item {
                    list_items.push((meta.list_id.clone(), node_id));
                    A11yRole::ListItem
                } else if *role == ButtonRole::ListRow {
                    A11yRole::Tab
                } else {
                    A11yRole::Button
                };
                nodes.push(A11yNode {
                    node_id,
                    role: role_kind,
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
            ResolvedKind::Slider {
                id,
                label,
                value,
                min,
                max,
                step,
                tooltip,
                ..
            } => {
                if !laid_out(node) || !visible(node, tree) {
                    continue;
                }
                let node_id = slider_node_id(id);
                if !seen.insert(node_id) {
                    continue;
                }
                if let Some(text) = tooltip {
                    descriptions.push((node_id, text.clone()));
                }
                nodes.push(A11yNode {
                    node_id,
                    role: A11yRole::Slider,
                    label: label.clone(),
                    value: None,
                    bounds: node.rect,
                    disabled: false,
                    actions: vec![
                        A11yAction::Focus,
                        A11yAction::SetValue,
                        A11yAction::Increment,
                        A11yAction::Decrement,
                    ],
                    children: Vec::new(),
                    selected: false,
                    character_lengths: Vec::new(),
                    selection: None,
                });
                numeric_ranges.push((
                    node_id,
                    A11yNumeric {
                        value: f64::from(*value),
                        min: f64::from(*min),
                        max: f64::from(*max),
                        step: f64::from(*step),
                    },
                ));
                children.push(node_id);
            }
            ResolvedKind::Label {
                id,
                text,
                table_cell,
                ..
            } => {
                if text.is_empty() || !laid_out(node) || !visible(node, tree) {
                    continue;
                }
                let entry = label_a11y_node(id.as_deref(), text, node, index, table_cell.as_ref());
                if !seen.insert(entry.node.node_id) {
                    continue;
                }
                if let Some(cell) = entry.table_cell {
                    table_cells.push(cell);
                } else {
                    children.push(entry.node.node_id);
                }
                nodes.push(entry.node);
            }
            ResolvedKind::List { id } if laid_out(node) && visible(node, tree) => {
                let entry = list_a11y_node(node, id);
                list_nodes.push((id.clone(), entry.node_id));
                children.push(entry.node_id);
                nodes.push(entry);
            }
            ResolvedKind::Table { id } if laid_out(node) && visible(node, tree) => {
                let entry = table_a11y_node(node, id);
                table_nodes.push((id.clone(), entry.node_id));
                children.push(entry.node_id);
                nodes.push(entry);
            }
            _ => {}
        }
    }

    group_tables(&mut nodes, &mut children, &table_nodes, &table_cells);
    group_list_items(&mut nodes, &mut children, &list_nodes, &list_items);
    if let Some(sheet) = &tree.sheet {
        crate::a11y_sheet::wrap_sheet_dialog(&mut nodes, &mut children, sheet.bounds);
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
    let focus = resolve_focus(focused, &nodes, root_id);
    let mut all = Vec::with_capacity(nodes.len() + 1);
    all.push(root);
    all.extend(nodes);
    A11ySnapshot {
        title: title.to_string(),
        window_size,
        focus,
        nodes: all,
        numeric_ranges,
        toggles,
        descriptions,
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
        let nodes = match &tree.sheet {
            Some(sheet) => &tree.nodes[sheet.first_node..],
            None => &tree.nodes[..],
        };
        for node in nodes {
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
                ResolvedKind::Slider { id, .. } if laid_out(node) && visible(node, tree) => id,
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
}
