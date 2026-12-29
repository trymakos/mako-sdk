use crate::element::{Element, Label, LayoutStyle};
use crate::events::FontWeight;
use crate::style::Align;
use mako_theme::ButtonRole;

impl<M> Element<M> {
    /// A composite segmented control built from SDK buttons.
    ///
    /// Each option's key becomes `{id_prefix}-{key}`; the closure maps a key to the app message.
    pub fn segmented_control(
        id_prefix: &str,
        options: &[(&str, &str)],
        selected: &str,
        mut message: impl FnMut(&str) -> M,
    ) -> Element<M> {
        let buttons: Vec<Element<M>> = options
            .iter()
            .map(|&(key, label)| {
                let is_selected = key == selected;
                let mut button = Element::button(format!("{id_prefix}-{key}"), label, message(key))
                    .role(if is_selected {
                        ButtonRole::Primary
                    } else {
                        ButtonRole::Secondary
                    })
                    .font_size(11.5)
                    .font_weight(FontWeight::Semibold)
                    .style(LayoutStyle::default().width(88.0).height(30.0));
                button.choice = Some(is_selected);
                button.into_element()
            })
            .collect();
        Element::hstack(buttons)
            .id(id_prefix)
            .style(LayoutStyle::default().gap(6.0).align(Align::Center))
            .into_element()
    }

    /// A composite settings row: a growing label with a first-class switch and optional tooltip.
    pub fn toggle_row(
        id: &str,
        label: &str,
        on: bool,
        on_change: M,
        tooltip: Option<&str>,
    ) -> Element<M> {
        let mut switch = Element::switch(id, label, on, on_change);
        if let Some(text) = tooltip {
            switch = switch.tooltip(text);
        }
        Element::hstack(vec![
            Label::new(label)
                .id(format!("{id}-label"))
                .font_size(13.0)
                .style(LayoutStyle::default().grow(1.0))
                .into_element(),
            switch.into_element(),
        ])
        .id(format!("{id}-row"))
        .style(LayoutStyle::default().gap(10.0).align(Align::Center))
        .into_element()
    }
}
