//! Live UIA validator for the semantic `List` widget.

use mako_core::{Edges, Locale};
use mako_platform::{RunConfig, run_app};
use mako_ui::{Command, Element, Label, LayoutStyle, MakoApp, ViewContext, WindowScaffold};

const ITEMS: &[(&str, &str)] = &[("small", "Small"), ("medium", "Medium"), ("large", "Large")];

struct ListGate {
    selected: String,
}

impl Default for ListGate {
    fn default() -> Self {
        Self {
            selected: "medium".into(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Msg {
    Select(String),
}

impl MakoApp for ListGate {
    type Message = Msg;

    fn title(&self, _locale: Locale) -> String {
        "List Gate".into()
    }

    fn update(&mut self, message: Msg, _now_unix_s: i64) -> Vec<Command> {
        match message {
            Msg::Select(key) => self.selected = key,
        }
        Vec::new()
    }

    fn view(&self, _ctx: &ViewContext<'_>) -> Element<Msg> {
        let list = Element::list("rows", ITEMS, Some(self.selected.as_str()), |key| {
            Msg::Select(key.to_string())
        })
        .style(LayoutStyle::default().width(320.0).gap(4.0));
        let body = Element::vstack(vec![
            Label::new("Use Up/Down/Home/End or select a row.")
                .font_size(11.5)
                .secondary()
                .into_element(),
            list.into_element(),
            Label::new(format!("Selected: {}", self.selected))
                .id("selected-label")
                .font_size(13.0)
                .into_element(),
        ])
        .style(
            LayoutStyle::default()
                .padding(Edges::new(18.0, 16.0, 18.0, 16.0))
                .gap(12.0),
        )
        .into_element();
        Element::WindowScaffold(WindowScaffold::new("List Gate", body))
    }
}

fn main() {
    if let Err(err) = run_app(ListGate::default(), RunConfig::for_system()) {
        eprintln!("list_gate error: {err}");
        std::process::exit(1);
    }
}
