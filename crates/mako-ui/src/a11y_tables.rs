//! Table semantics helpers for the accessibility snapshot.

use mako_core::Rect;

use crate::a11y::{A11yNode, A11yRole, fnv1a};
use crate::resolved::ResolvedNode;

#[derive(Debug, Clone)]
pub(crate) struct TableCellInfo {
    pub table_id: String,
    pub row_index: usize,
    pub col_index: usize,
    pub header: bool,
    pub node_id: u64,
    pub bounds: Rect,
}

pub(crate) fn table_a11y_node<M>(node: &ResolvedNode<M>, id: &str) -> A11yNode {
    A11yNode {
        node_id: fnv1a(&format!("table:{id}")) | 2,
        role: A11yRole::Table,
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

/// Groups cell labels into rows under their table node.
pub(crate) fn group_tables(
    nodes: &mut Vec<A11yNode>,
    root_children: &mut Vec<u64>,
    table_nodes: &[(String, u64)],
    cells: &[TableCellInfo],
) {
    for (table_id, table_node_id) in table_nodes {
        let table_cells: Vec<&TableCellInfo> = cells
            .iter()
            .filter(|cell| &cell.table_id == table_id)
            .collect();
        if table_cells.is_empty() {
            continue;
        }
        let mut header_ids = Vec::new();
        let mut row_ids = Vec::new();
        let mut row_indices: Vec<usize> = table_cells.iter().map(|cell| cell.row_index).collect();
        row_indices.sort_unstable();
        row_indices.dedup();
        for row_index in row_indices {
            let mut row_cells: Vec<&TableCellInfo> = table_cells
                .iter()
                .filter(|cell| cell.row_index == row_index)
                .copied()
                .collect();
            row_cells.sort_by_key(|cell| cell.col_index);
            if row_cells.iter().any(|cell| cell.header) {
                header_ids.extend(row_cells.iter().map(|cell| cell.node_id));
                continue;
            }
            let row_id = fnv1a(&format!("row:{table_id}:{row_index}")) | 2;
            let row_children: Vec<u64> = row_cells.iter().map(|cell| cell.node_id).collect();
            nodes.push(A11yNode {
                node_id: row_id,
                role: A11yRole::Row,
                label: String::new(),
                value: None,
                bounds: union_bounds(&row_cells),
                disabled: false,
                actions: Vec::new(),
                children: row_children,
                selected: false,
                character_lengths: Vec::new(),
                selection: None,
            });
            row_ids.push(row_id);
        }
        let cell_ids: Vec<u64> = table_cells.iter().map(|cell| cell.node_id).collect();
        root_children.retain(|id| !cell_ids.contains(id));
        let mut children = header_ids;
        children.extend(row_ids);
        if let Some(table) = nodes.iter_mut().find(|node| node.node_id == *table_node_id) {
            table.children = children;
        }
    }
}

fn union_bounds(cells: &[&TableCellInfo]) -> Rect {
    let mut x0 = f32::INFINITY;
    let mut y0 = f32::INFINITY;
    let mut x1 = f32::NEG_INFINITY;
    let mut y1 = f32::NEG_INFINITY;
    for cell in cells {
        let bounds = cell.bounds;
        x0 = x0.min(bounds.x);
        y0 = y0.min(bounds.y);
        x1 = x1.max(bounds.x + bounds.width);
        y1 = y1.max(bounds.y + bounds.height);
    }
    if x0.is_finite() {
        Rect::new(x0, y0, (x1 - x0).max(0.0), (y1 - y0).max(0.0))
    } else {
        Rect::ZERO
    }
}
