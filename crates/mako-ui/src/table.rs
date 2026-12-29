//! Read-only semantic table builder using aligned label cells.

use crate::element::{Element, Label, LayoutStyle, Stack, StackDir, TableCellMeta};
use crate::events::FontWeight;

impl<M> Element<M> {
    /// A read-only semantic table: header row plus aligned cell labels.
    ///
    /// `columns` are `(title, width)` pairs; rows provide cell text per column. The returned
    /// stack is styled with a 2 px row gap and can be customized with `.style(...)`.
    pub fn table(id: impl Into<String>, columns: &[(&str, f32)], rows: &[&[&str]]) -> Stack<M> {
        let id = id.into();
        let col_count = columns.len();
        let row_count = rows.len() + 1;
        let mut children = Vec::with_capacity(row_count);
        let header: Vec<Element<M>> = columns
            .iter()
            .enumerate()
            .map(|(col_index, (title, width))| {
                let mut cell = Label::new(*title)
                    .font_size(12.0)
                    .weight(FontWeight::Semibold)
                    .style(LayoutStyle::default().width(*width).height(22.0));
                cell.table_cell = Some(TableCellMeta {
                    table_id: id.clone(),
                    row_index: 0,
                    col_index,
                    row_count,
                    col_count,
                    header: true,
                });
                cell.into_element()
            })
            .collect();
        children.push(Element::hstack(header).into_element());
        for (row_index, row) in rows.iter().enumerate() {
            let row_index = row_index + 1;
            let cells: Vec<Element<M>> = columns
                .iter()
                .enumerate()
                .map(|(col_index, (_, width))| {
                    let text = row.get(col_index).copied().unwrap_or("");
                    let mut cell = Label::new(text)
                        .font_size(12.0)
                        .style(LayoutStyle::default().width(*width).height(22.0));
                    cell.table_cell = Some(TableCellMeta {
                        table_id: id.clone(),
                        row_index,
                        col_index,
                        row_count,
                        col_count,
                        header: false,
                    });
                    cell.into_element()
                })
                .collect();
            children.push(Element::hstack(cells).into_element());
        }
        Stack {
            id: Some(id.clone()),
            dir: StackDir::Vertical,
            style: LayoutStyle::default().gap(2.0),
            children,
            list: false,
            table: Some(id),
        }
    }
}
