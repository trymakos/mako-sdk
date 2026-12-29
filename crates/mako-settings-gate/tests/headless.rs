use mako_core::{ColorMode, Point, QualityTier, ThemeId};
use mako_settings_gate::app::{Section, SettingsGateApp};
use mako_test::TestHarness;
use mako_ui::{A11yAction, A11yRole, Command, FileDialogMode, Key, Modifiers};

#[test]
fn appearance_controls_apply_live_and_do_not_clip() {
    let mut h = TestHarness::new(SettingsGateApp::default());
    assert_eq!(h.app().section(), Section::General);
    assert_eq!(h.theme().id, ThemeId::GoldenGate);

    h.click("nav-appearance");
    assert_eq!(h.app().section(), Section::Appearance);
    h.assert_no_clipped_buttons();
    assert!(!h.render().paint_list.commands.is_empty());

    h.click("theme-macos-10");
    assert_eq!(h.theme().id, ThemeId::MacOs10);
    h.assert_no_clipped_buttons();

    h.click("color-light");
    assert_eq!(h.theme().mode, ColorMode::Light);
    h.assert_no_clipped_buttons();

    h.click("quality-lite");
    assert_eq!(h.theme().quality, QualityTier::Lite);
    h.assert_no_clipped_buttons();

    h.click("theme-golden-gate");
    h.click("color-dark");
    h.click("quality-balanced");
    assert_eq!(h.theme().id, ThemeId::GoldenGate);
    assert_eq!(h.theme().mode, ColorMode::Dark);
    assert_eq!(h.theme().quality, QualityTier::Balanced);
}

#[test]
fn general_toggles_keep_state_and_render_without_clipping() {
    let mut h = TestHarness::new(SettingsGateApp::default());
    assert!(!h.app().launch_at_login());
    assert!(!h.app().run_as_admin());

    h.click("toggle-login");
    assert!(h.app().launch_at_login());
    h.click("toggle-admin");
    assert!(h.app().run_as_admin());
    h.assert_no_clipped_buttons();
    assert!(!h.render().paint_list.commands.is_empty());

    h.click("toggle-login");
    h.click("toggle-admin");
    assert!(!h.app().launch_at_login());
    assert!(!h.app().run_as_admin());
}

#[test]
fn both_locales_render_the_validator() {
    for locale in [mako_core::Locale::EnUs, mako_core::Locale::PtBr] {
        let mut h = TestHarness::new(SettingsGateApp::default());
        h.set_locale(locale);
        h.assert_no_clipped_buttons();
        h.click("nav-appearance");
        h.assert_no_clipped_buttons();
        assert!(!h.render().paint_list.commands.is_empty());
    }
}

#[test]
fn general_display_name_accepts_keyboard_input_and_is_accessible() {
    let mut harness = TestHarness::new(SettingsGateApp::default());
    let rect = harness.rect("general-display-name");
    harness.click_at(Point::new(
        rect.x + rect.width - 12.0,
        rect.y + rect.height * 0.5,
    ));
    assert_eq!(harness.focus_id(), Some("general-display-name"));

    for character in "Mako".chars() {
        harness.press_key(Key::Character(character.to_string()), Modifiers::default());
    }
    assert_eq!(harness.app().display_name(), "Mako");
    harness.assert_no_clipped_buttons();

    let snapshot = harness.accessibility_snapshot();
    let input = snapshot
        .nodes
        .iter()
        .find(|node| node.role == A11yRole::TextInput)
        .expect("display-name text input");
    assert_eq!(input.value.as_deref(), Some("Mako"));
    assert_eq!(input.selection, Some((4, 4)));
}

#[test]
fn sidebar_tabs_expose_selection_and_activate_via_a11y_click() {
    let mut harness = TestHarness::new(SettingsGateApp::default());
    let snapshot = harness.accessibility_snapshot();
    let general = snapshot
        .nodes
        .iter()
        .find(|node| node.role == A11yRole::Tab && node.label == "General")
        .expect("General tab");
    let appearance = snapshot
        .nodes
        .iter()
        .find(|node| node.role == A11yRole::Tab && node.label == "Appearance")
        .expect("Appearance tab");
    assert!(general.selected);
    assert!(!appearance.selected);

    assert!(harness.perform_a11y_action(appearance.node_id, A11yAction::Click));
    assert_eq!(harness.app().section(), Section::Appearance);
    let snapshot = harness.accessibility_snapshot();
    let general = snapshot
        .nodes
        .iter()
        .find(|node| node.role == A11yRole::Tab && node.label == "General")
        .expect("General tab");
    let appearance = snapshot
        .nodes
        .iter()
        .find(|node| node.role == A11yRole::Tab && node.label == "Appearance")
        .expect("Appearance tab");
    assert!(!general.selected);
    assert!(appearance.selected);
}

#[test]
fn appearance_slider_exposes_range_and_updates_dock_icon_size() {
    let mut harness = TestHarness::new(SettingsGateApp::default());
    harness.click("nav-appearance");
    assert_eq!(harness.app().dock_icon_size(), 48.0);

    let snapshot = harness.accessibility_snapshot();
    let slider = snapshot
        .nodes
        .iter()
        .find(|node| node.role == A11yRole::Slider)
        .expect("dock icon size slider");
    let numeric = snapshot
        .numeric_ranges
        .iter()
        .find(|(id, _)| *id == slider.node_id)
        .map(|(_, numeric)| *numeric)
        .expect("slider numeric range");
    assert_eq!(
        (numeric.value, numeric.min, numeric.max, numeric.step),
        (48.0, 32.0, 64.0, 2.0)
    );

    assert!(harness.a11y_set_slider_value(slider.node_id, 60.0));
    assert_eq!(harness.app().dock_icon_size(), 60.0);
    assert!(harness.perform_a11y_action(slider.node_id, A11yAction::Focus));
    assert_eq!(harness.focus_id(), Some("dock-icon-size"));
    harness.press_key(Key::ArrowRight, Modifiers::default());
    assert_eq!(harness.app().dock_icon_size(), 62.0);
    harness.assert_no_clipped_buttons();
}

#[test]
fn appearance_segmented_options_expose_radio_selection_and_a11y_click() {
    let mut harness = TestHarness::new(SettingsGateApp::default());
    harness.click("nav-appearance");

    let snapshot = harness.accessibility_snapshot();
    let golden = snapshot
        .nodes
        .iter()
        .find(|node| node.role == A11yRole::RadioButton && node.label == "Golden Gate")
        .expect("Golden Gate radio");
    let macos = snapshot
        .nodes
        .iter()
        .find(|node| node.role == A11yRole::RadioButton && node.label == "macOS 10")
        .expect("macOS 10 radio");
    let selected = |snapshot: &mako_ui::A11ySnapshot, node_id: u64| {
        snapshot
            .toggles
            .iter()
            .find(|(id, _)| *id == node_id)
            .map(|(_, on)| *on)
    };
    assert_eq!(selected(&snapshot, golden.node_id), Some(true));
    assert_eq!(selected(&snapshot, macos.node_id), Some(false));

    assert!(harness.perform_a11y_action(macos.node_id, A11yAction::Click));
    assert_eq!(harness.theme().id, ThemeId::MacOs10);
    let snapshot = harness.accessibility_snapshot();
    assert_eq!(selected(&snapshot, golden.node_id), Some(false));
    assert_eq!(selected(&snapshot, macos.node_id), Some(true));
}

#[test]
fn native_file_dialog_command_and_result_update_the_pane() {
    let mut harness = TestHarness::new(SettingsGateApp::default());
    assert_eq!(harness.app().picked_file(), None);

    harness.click("pick-file");
    let commands = harness.take_commands();
    assert_eq!(commands.len(), 1);
    match &commands[0] {
        Command::FileDialog(request) => {
            assert_eq!(request.id, "settings-pick-file");
            assert_eq!(request.mode, FileDialogMode::Open);
            assert_eq!(request.title, "Choose a file for the validator");
            assert_eq!(request.filters.len(), 1);
            assert_eq!(request.filters[0].pattern, "*.txt");
        }
        other => panic!("expected a file dialog command, got {other:?}"),
    }

    assert!(harness.handle_file_result("settings-pick-file", Some("C:\\tmp\\note.txt".into())));
    assert_eq!(harness.app().picked_file(), Some("C:\\tmp\\note.txt"));
    let snapshot = harness.accessibility_snapshot();
    assert!(
        snapshot
            .nodes
            .iter()
            .any(|node| node.label.contains("Selected file: C:\\tmp\\note.txt"))
    );

    assert!(!harness.handle_file_result("other-id", None));
    assert!(harness.handle_file_result("settings-pick-file", None));
    assert_eq!(harness.app().picked_file(), None);
    let snapshot = harness.accessibility_snapshot();
    assert!(
        snapshot
            .nodes
            .iter()
            .any(|node| node.label.contains("Selection cancelled."))
    );
    harness.assert_no_clipped_buttons();
}

#[test]
fn about_sheet_opens_closes_and_hides_background_from_a11y() {
    let mut harness = TestHarness::new(SettingsGateApp::default());
    harness.click("open-about");
    assert!(harness.app().about_open());

    let snapshot = harness.accessibility_snapshot();
    let dialog = snapshot
        .nodes
        .iter()
        .find(|node| node.role == A11yRole::Dialog)
        .expect("about dialog");
    assert!(!dialog.children.is_empty());
    let close = snapshot
        .nodes
        .iter()
        .find(|node| node.role == A11yRole::Button && node.label == "Close")
        .expect("sheet close button")
        .node_id;
    assert!(
        !snapshot
            .nodes
            .iter()
            .any(|node| node.label == "About" || node.label.contains("Start Mako at login"))
    );

    assert!(harness.perform_a11y_action(close, A11yAction::Click));
    assert!(!harness.app().about_open());
    let snapshot = harness.accessibility_snapshot();
    assert!(snapshot.nodes.iter().any(|node| node.label == "About"));
    assert!(
        !snapshot
            .nodes
            .iter()
            .any(|node| node.role == A11yRole::Dialog)
    );

    harness.click("open-about");
    harness.press_key(Key::Escape, Modifiers::default());
    assert!(!harness.app().about_open());
    harness.assert_no_clipped_buttons();
}
