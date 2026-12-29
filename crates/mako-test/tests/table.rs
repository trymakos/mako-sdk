use mako_core::Locale;
use mako_test::TestHarness;
use mako_ui::{
    A11yNode, A11yRole, Command, Element, MakoApp, PaintCmd, ViewContext, WindowScaffold,
};

struct TableApp;

impl MakoApp for TableApp {
    type Message = ();

    fn title(&self, _locale: Locale) -> String {
        "Table Test".into()
    }

    fn update(&mut self, _message: (), _now_unix_s: i64) -> Vec<Command> {
        Vec::new()
    }

    fn view(&self, _ctx: &ViewContext<'_>) -> Element<()> {
        let table = Element::table(
            "grid",
            &[("Name", 120.0), ("Value", 80.0)],
            &[&["Alpha", "1"][..], &["Beta", "2"][..]],
        );
        Element::WindowScaffold(WindowScaffold::new("Table Test", table.into_element()))
    }
}

fn child_nodes<'a>(snapshot: &'a mako_ui::A11ySnapshot, parent: &A11yNode) -> Vec<&'a A11yNode> {
    parent
        .children
        .iter()
        .map(|id| {
            snapshot
                .nodes
                .iter()
                .find(|node| node.node_id == *id)
                .expect("child node")
        })
        .collect()
}

#[test]
fn table_exposes_layout_headers_rows_and_nested_cells() {
    let harness = TestHarness::new(TableApp);
    let snapshot = harness.accessibility_snapshot();
    let table = snapshot
        .nodes
        .iter()
        .find(|node| node.role == A11yRole::Table)
        .expect("table");
    let children = child_nodes(&snapshot, table);
    let headers: Vec<&A11yNode> = children
        .iter()
        .filter(|node| node.role == A11yRole::ColumnHeader)
        .copied()
        .collect();
    let rows: Vec<&A11yNode> = children
        .iter()
        .filter(|node| node.role == A11yRole::Row)
        .copied()
        .collect();
    assert_eq!(headers.len(), 2);
    assert_eq!(
        headers
            .iter()
            .map(|node| node.label.as_str())
            .collect::<Vec<_>>(),
        vec!["Name", "Value"]
    );
    assert_eq!(rows.len(), 2);
    for row in &rows {
        let cells = child_nodes(&snapshot, row);
        assert_eq!(cells.len(), 2);
        assert!(cells.iter().all(|cell| cell.role == A11yRole::Cell));
    }
    let row_labels: Vec<Vec<&str>> = rows
        .iter()
        .map(|row| {
            child_nodes(&snapshot, row)
                .iter()
                .map(|cell| cell.label.as_str())
                .collect()
        })
        .collect();
    assert_eq!(row_labels, vec![vec!["Alpha", "1"], vec!["Beta", "2"]]);

    let root = &snapshot.nodes[0];
    assert!(root.children.contains(&table.node_id));
    let nested: Vec<u64> = headers
        .iter()
        .chain(rows.iter())
        .flat_map(|node| node.children.iter().copied())
        .chain(headers.iter().map(|node| node.node_id))
        .collect();
    assert!(!root.children.iter().any(|id| nested.contains(id)));
}

#[test]
fn table_cells_share_column_geometry_and_paint_text() {
    let mut harness = TestHarness::new(TableApp);
    let snapshot = harness.accessibility_snapshot();
    let table = snapshot
        .nodes
        .iter()
        .find(|node| node.role == A11yRole::Table)
        .expect("table");
    let children = child_nodes(&snapshot, table);
    let headers: Vec<&A11yNode> = children
        .iter()
        .filter(|node| node.role == A11yRole::ColumnHeader)
        .copied()
        .collect();
    let rows: Vec<&A11yNode> = children
        .iter()
        .filter(|node| node.role == A11yRole::Row)
        .copied()
        .collect();
    let first_row = child_nodes(&snapshot, rows[0]);
    let second_row = child_nodes(&snapshot, rows[1]);
    for index in 0..2 {
        assert_eq!(headers[index].bounds.x, first_row[index].bounds.x);
        assert_eq!(headers[index].bounds.width, first_row[index].bounds.width);
        assert_eq!(first_row[index].bounds.x, second_row[index].bounds.x);
    }
    assert!(headers[0].bounds.y < first_row[0].bounds.y);
    assert!(first_row[0].bounds.y < second_row[0].bounds.y);

    let frame = harness.render();
    let texts: Vec<&str> = frame
        .paint_list
        .commands
        .iter()
        .filter_map(|command| match command {
            PaintCmd::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    for text in ["Name", "Value", "Alpha", "Beta", "1", "2"] {
        assert!(texts.contains(&text), "missing painted text {text}");
    }
}
