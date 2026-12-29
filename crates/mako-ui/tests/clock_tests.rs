use std::cell::Cell;

use mako_core::{ColorMode, Locale, QualityTier, ThemeId};
use mako_ui::{Command, Element, MakoApp, UiSession, ViewContext};

#[derive(Default)]
struct ClockProbe {
    seen_update: Cell<Option<i64>>,
    seen_view: Cell<Option<i64>>,
}

impl MakoApp for ClockProbe {
    type Message = ();

    fn title(&self, _locale: Locale) -> String {
        "Clock".into()
    }

    fn update(&mut self, _message: (), now_unix_s: i64) -> Vec<Command> {
        self.seen_update.set(Some(now_unix_s));
        Vec::new()
    }

    fn view(&self, ctx: &ViewContext<'_>) -> Element<Self::Message> {
        self.seen_view.set(Some(ctx.now_unix_s));
        Element::divider()
    }
}

#[test]
fn injected_clock_reaches_update_and_view_and_follows_session_changes() {
    let mut session = UiSession::new(
        ClockProbe::default(),
        ThemeId::GoldenGate,
        ColorMode::Dark,
        QualityTier::Balanced,
        Locale::EnUs,
    );

    session.set_now_unix_s(86_430);
    assert_eq!(session.app().seen_view.get(), Some(86_430));
    assert_eq!(session.now_unix_s(), 86_430);

    session.dispatch(());
    assert_eq!(session.app().seen_update.get(), Some(86_430));

    session.set_now_unix_s(86_431);
    assert_eq!(session.app().seen_view.get(), Some(86_431));
    assert_eq!(session.now_unix_s(), 86_431);
}
