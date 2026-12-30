use mako_core::Locale;
use mako_platform::{RunConfig, run_app};
use mako_ui::{Command, Element, Label, LayoutStyle, MakoApp, ViewContext, WindowScaffold};

struct ScrollGateApp {
    last: Option<usize>,
}

#[derive(Clone, Debug, PartialEq)]
enum Msg {
    Select(usize),
}

impl MakoApp for ScrollGateApp {
    type Message = Msg;

    fn title(&self, _locale: Locale) -> String {
        "ScrollView Gate".into()
    }

    fn update(&mut self, message: Msg, _now_unix_s: i64) -> Vec<Command> {
        match message {
            Msg::Select(idx) => self.last = Some(idx),
        }
        Vec::new()
    }

    fn view(&self, _ctx: &ViewContext<'_>) -> Element<Msg> {
        let status = match self.last {
            Some(idx) => format!("Selected row: {idx}"),
            None => "Scroll with wheel and click a row".into(),
        };
        let rows: Vec<Element<Msg>> = (0..16)
            .map(|i| {
                Element::button(format!("row-{i}"), format!("Item {i}"), Msg::Select(i))
                    .selected(self.last == Some(i))
                    .style(LayoutStyle::default().height(32.0))
                    .into_element()
            })
            .collect();
        let scroll = Element::scroll_view(
            "demo-scroll",
            Element::vstack(rows)
                .style(LayoutStyle::default().gap(6.0))
                .into_element(),
        )
        .style(LayoutStyle::default().width(280.0).height(180.0))
        .into_element();
        Element::WindowScaffold(WindowScaffold::new(
            "ScrollView Gate",
            Element::vstack(vec![Label::new(status).into_element(), scroll])
                .style(LayoutStyle::default().gap(10.0))
                .into_element(),
        ))
    }
}

fn main() {
    let _ = run_app(ScrollGateApp { last: None }, RunConfig::default());
}
