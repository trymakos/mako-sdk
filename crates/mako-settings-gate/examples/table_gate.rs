//! Live UIA validator for the read-only semantic `Table` widget.

use mako_core::{Edges, Locale};
use mako_platform::{RunConfig, run_app};
use mako_ui::{Command, Element, Label, LayoutStyle, MakoApp, ViewContext, WindowScaffold};

struct TableGate;

impl MakoApp for TableGate {
    type Message = ();

    fn title(&self, _locale: Locale) -> String {
        "Table Gate".into()
    }

    fn update(&mut self, _message: (), _now_unix_s: i64) -> Vec<Command> {
        Vec::new()
    }

    fn view(&self, _ctx: &ViewContext<'_>) -> Element<()> {
        let body = Element::vstack(vec![
            Label::new("Validator table").font_size(16.0).into_element(),
            Element::table(
                "grid",
                &[("Name", 140.0), ("Value", 100.0)],
                &[&["Alpha", "1"][..], &["Beta", "2"][..]],
            )
            .into_element(),
        ])
        .style(LayoutStyle::default().padding(Edges::all(20.0)).gap(10.0))
        .into_element();
        Element::WindowScaffold(WindowScaffold::new("Table Gate", body))
    }
}

fn main() {
    if let Err(err) = run_app(TableGate, RunConfig::for_system()) {
        eprintln!("table_gate error: {err}");
        std::process::exit(1);
    }
}
