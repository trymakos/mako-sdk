//! Live UIA validator for the modal `Sheet` API.

use mako_core::{Edges, Locale};
use mako_platform::{RunConfig, run_app};
use mako_ui::{Command, Element, Label, LayoutStyle, MakoApp, Sheet, ViewContext, WindowScaffold};

struct SheetGate {
    open: bool,
    clicks: u32,
}

impl Default for SheetGate {
    fn default() -> Self {
        Self {
            open: true,
            clicks: 0,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Msg {
    Open,
    Dismiss,
    Action,
}

impl MakoApp for SheetGate {
    type Message = Msg;

    fn title(&self, _locale: Locale) -> String {
        "Sheet Gate".into()
    }

    fn update(&mut self, message: Msg, _now_unix_s: i64) -> Vec<Command> {
        match message {
            Msg::Open => self.open = true,
            Msg::Dismiss => self.open = false,
            Msg::Action => self.clicks += 1,
        }
        Vec::new()
    }

    fn view(&self, _ctx: &ViewContext<'_>) -> Element<Msg> {
        let body = Element::vstack(vec![
            Label::new("Background content").into_element(),
            Element::button("reopen-sheet", "Reopen sheet", Msg::Open)
                .style(LayoutStyle::default().width(160.0).height(30.0))
                .into_element(),
        ])
        .style(LayoutStyle::default().padding(Edges::all(20.0)).gap(10.0))
        .into_element();
        Element::WindowScaffold(WindowScaffold::new("Sheet Gate", body))
    }

    fn sheet(&self, _ctx: &ViewContext<'_>) -> Option<Sheet<Msg>> {
        if !self.open {
            return None;
        }
        let content = Element::vstack(vec![
            Label::new("Sheet dialog")
                .font_size(16.0)
                .style(LayoutStyle::default().width(240.0).height(22.0))
                .into_element(),
            Label::new(format!("Clicks: {}", self.clicks))
                .id("sheet-clicks")
                .font_size(13.0)
                .style(LayoutStyle::default().width(240.0).height(18.0))
                .into_element(),
            Element::button("sheet-action", "Sheet action", Msg::Action)
                .style(LayoutStyle::default().width(160.0).height(30.0))
                .into_element(),
            Element::button("close-sheet", "Close sheet", Msg::Dismiss)
                .style(LayoutStyle::default().width(160.0).height(30.0))
                .into_element(),
        ])
        .style(LayoutStyle::default().width(240.0).gap(8.0))
        .into_element();
        Some(Sheet::new("sheet-gate", 300.0, content, Msg::Dismiss))
    }
}

fn main() {
    if let Err(err) = run_app(SheetGate::default(), RunConfig::for_system()) {
        eprintln!("sheet_gate error: {err}");
        std::process::exit(1);
    }
}
