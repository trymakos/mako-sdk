//! Semantic list builder: a `List` container of selectable `ListItem` rows.

use mako_theme::ButtonRole;

use crate::element::{Element, LayoutStyle, ListItemMeta, Stack, StackDir};

impl<M> Element<M> {
    /// A vertical list of selectable rows.
    ///
    /// `items` are `(key, label)` pairs. The selected key marks its row; selecting a row
    /// dispatches `on_select(key)`. Rows are exposed as `ListItem` under a `List` container;
    /// Up/Down/Home/End move and select when a row is focused. Style the returned stack with
    /// a width (and gap) as needed.
    pub fn list(
        id: impl Into<String>,
        items: &[(&str, &str)],
        selected: Option<&str>,
        mut on_select: impl FnMut(&str) -> M,
    ) -> Stack<M> {
        let id = id.into();
        let count = items.len();
        let children = items
            .iter()
            .enumerate()
            .map(|(index, &(key, label))| {
                let mut button = Element::button(format!("{id}-{key}"), label, on_select(key))
                    .role(ButtonRole::ListRow)
                    .selected(selected == Some(key))
                    .font_size(13.0)
                    .style(LayoutStyle::default().height(30.0));
                button.list_item = Some(ListItemMeta {
                    list_id: id.clone(),
                    index,
                    count,
                });
                button.into_element()
            })
            .collect();
        Stack {
            id: Some(id),
            dir: StackDir::Vertical,
            style: LayoutStyle::default(),
            children,
            list: true,
            table: None,
        }
    }
}
