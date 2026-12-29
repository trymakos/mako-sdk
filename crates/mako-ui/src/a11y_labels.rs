//! Label and button-name helpers for the accessibility snapshot.

use crate::a11y::{A11yNode, A11yRole, fnv1a};
use crate::a11y_tables::TableCellInfo;
use crate::element::TableCellMeta;
use crate::resolved::ResolvedNode;

pub(crate) struct LabelEntry {
    pub node: A11yNode,
    pub table_cell: Option<TableCellInfo>,
}

fn label_node_id(id: Option<&str>, index: usize, text: &str) -> u64 {
    match id {
        Some(id) => fnv1a(&format!("label:{id}")) | 2,
        None => fnv1a(&format!("label:{index}:{text}")) | 2,
    }
}

pub(crate) fn button_accessible_name(
    label: &str,
    sublabel: Option<&str>,
    left_tag: Option<&str>,
) -> String {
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

pub(crate) fn label_a11y_node<M>(
    id: Option<&str>,
    text: &str,
    node: &ResolvedNode<M>,
    index: usize,
    table_cell: Option<&TableCellMeta>,
) -> LabelEntry {
    let node_id = label_node_id(id, index, text);
    let role = match table_cell {
        Some(meta) if meta.header => A11yRole::ColumnHeader,
        Some(_) => A11yRole::Cell,
        None => A11yRole::Label,
    };
    let cell = table_cell.map(|meta| TableCellInfo {
        table_id: meta.table_id.clone(),
        row_index: meta.row_index,
        col_index: meta.col_index,
        header: meta.header,
        node_id,
        bounds: node.rect,
    });
    let node = A11yNode {
        node_id,
        role,
        label: text.to_string(),
        value: Some(text.to_string()),
        bounds: node.rect,
        disabled: false,
        actions: Vec::new(),
        children: Vec::new(),
        selected: false,
        character_lengths: Vec::new(),
        selection: None,
    };
    LabelEntry {
        node,
        table_cell: cell,
    }
}
