use mako_core::Locale;
use mako_test::TestHarness;
use mako_ui::{
    Button, Command, Element, FileDialogMode, FileDialogRequest, FileFilter, LayoutStyle, MakoApp,
    ViewContext,
};

#[derive(Default)]
struct DialogApp {
    results: Vec<Option<String>>,
}

#[derive(Clone, Debug, PartialEq)]
enum Msg {
    Open,
    Save,
    Picked(Option<String>),
}

fn sized(button: Button<Msg>) -> Element<Msg> {
    button
        .style(LayoutStyle::default().width(140.0).height(32.0))
        .into_element()
}

impl MakoApp for DialogApp {
    type Message = Msg;

    fn title(&self, _locale: Locale) -> String {
        "Dialog Test".into()
    }

    fn update(&mut self, message: Msg, _now_unix_s: i64) -> Vec<Command> {
        match message {
            Msg::Open => return vec![Command::FileDialog(open_request())],
            Msg::Save => return vec![Command::FileDialog(save_request())],
            Msg::Picked(path) => self.results.push(path),
        }
        Vec::new()
    }

    fn view(&self, _ctx: &ViewContext<'_>) -> Element<Msg> {
        Element::vstack(vec![
            sized(Element::button("btn-open", "Open", Msg::Open)),
            sized(Element::button("btn-save", "Save", Msg::Save)),
        ])
        .into_element()
    }

    fn on_file_result(&self, id: &str, path: Option<String>) -> Option<Msg> {
        (id == "pick-open" || id == "pick-save").then_some(Msg::Picked(path))
    }
}

fn open_request() -> FileDialogRequest {
    FileDialogRequest::open("pick-open", "Open file").filter("Text files", "*.txt")
}

fn save_request() -> FileDialogRequest {
    FileDialogRequest::save("pick-save", "Save file", "untitled.txt").filter("Text files", "*.txt")
}

#[test]
fn button_returns_typed_dialog_requests() {
    let mut harness = TestHarness::new(DialogApp::default());
    harness.click("btn-open");
    assert_eq!(
        harness.take_commands(),
        vec![Command::FileDialog(open_request())]
    );
    harness.click("btn-save");
    assert_eq!(
        harness.take_commands(),
        vec![Command::FileDialog(save_request())]
    );
    assert_eq!(open_request().mode, FileDialogMode::Open);
    assert_eq!(
        open_request().filters,
        vec![FileFilter::new("Text files", "*.txt")]
    );
    assert_eq!(save_request().mode, FileDialogMode::Save);
    assert_eq!(
        save_request().suggested_name.as_deref(),
        Some("untitled.txt")
    );
}

#[test]
fn dialog_results_and_cancel_reach_the_app() {
    let mut harness = TestHarness::new(DialogApp::default());
    assert!(harness.handle_file_result("pick-open", Some("C:\\tmp\\note.txt".into())));
    assert!(harness.handle_file_result("pick-open", None));
    assert_eq!(
        harness.app().results,
        vec![Some("C:\\tmp\\note.txt".into()), None]
    );
    assert!(!harness.handle_file_result("unknown", None));
}
