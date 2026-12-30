use mako_core::{MotionPreference, Point, Size};
use mako_platform::linux_support::{
    LinuxDialogTool, LinuxResizeEdge, build_dialog_args, ime_cursor_area_logical,
    linux_resize_edge, parse_dialog_output, parse_reduced_motion,
};
use mako_ui::{FileDialogMode, FileDialogRequest, FileFilter};

#[test]
fn zenity_open_and_save_args_include_title_filters_and_confirm_overwrite() {
    let open = FileDialogRequest {
        id: "open-doc".into(),
        mode: FileDialogMode::Open,
        title: "Choose file".into(),
        filters: vec![FileFilter::new("Text", "*.txt;*.md")],
        suggested_name: None,
    };
    let args = build_dialog_args(&open, LinuxDialogTool::Zenity);
    assert!(args.contains(&"--file-selection".to_string()));
    assert!(!args.contains(&"--save".to_string()));
    assert!(args.contains(&"--title=Choose file".to_string()));
    assert!(args.contains(&"--file-filter=Text | *.txt *.md".to_string()));

    let save = FileDialogRequest {
        id: "save-doc".into(),
        mode: FileDialogMode::Save,
        title: "Save note".into(),
        filters: vec![],
        suggested_name: Some("notes.txt".into()),
    };
    let args = build_dialog_args(&save, LinuxDialogTool::Zenity);
    assert!(args.contains(&"--save".to_string()));
    assert!(args.contains(&"--confirm-overwrite".to_string()));
    assert!(args.contains(&"--filename=notes.txt".to_string()));
}

#[test]
fn kdialog_args_and_output_parsing_handle_selection_and_cancel() {
    let req = FileDialogRequest {
        id: "open".into(),
        mode: FileDialogMode::Open,
        title: "Pick".into(),
        filters: vec![FileFilter::new("Text", "*.txt")],
        suggested_name: None,
    };
    let args = build_dialog_args(&req, LinuxDialogTool::Kdialog);
    assert!(args.contains(&"--getopenfilename".to_string()));
    assert!(args.contains(&"--title".to_string()));
    assert!(args.contains(&"Pick".to_string()));
    assert!(args.iter().any(|a| a.contains("*.txt")));

    assert_eq!(
        parse_dialog_output(true, "/home/daniel/notes.txt\n"),
        Some("/home/daniel/notes.txt".to_string())
    );
    assert_eq!(parse_dialog_output(false, "/home/daniel/notes.txt\n"), None);
    assert_eq!(parse_dialog_output(true, "   \n"), None);
}

#[test]
fn reduced_motion_parses_env_and_gsettings_sources() {
    assert_eq!(
        parse_reduced_motion(Some("1"), None, None),
        MotionPreference::Reduced
    );
    assert_eq!(
        parse_reduced_motion(Some("0"), Some("0"), Some("false")),
        MotionPreference::Standard
    );
    assert_eq!(
        parse_reduced_motion(None, Some("0"), None),
        MotionPreference::Reduced
    );
    assert_eq!(
        parse_reduced_motion(None, None, Some("false\n")),
        MotionPreference::Reduced
    );
    assert_eq!(
        parse_reduced_motion(None, None, Some("true\n")),
        MotionPreference::Standard
    );
}

#[test]
fn borderless_resize_edges_and_corners_are_detected() {
    let size = Size::new(600.0, 400.0);
    assert_eq!(
        linux_resize_edge(Point::new(2.0, 2.0), size, 6.0),
        Some(LinuxResizeEdge::NorthWest)
    );
    assert_eq!(
        linux_resize_edge(Point::new(598.0, 398.0), size, 6.0),
        Some(LinuxResizeEdge::SouthEast)
    );
    assert_eq!(
        linux_resize_edge(Point::new(300.0, 2.0), size, 6.0),
        Some(LinuxResizeEdge::North)
    );
    assert_eq!(
        linux_resize_edge(Point::new(597.0, 200.0), size, 6.0),
        Some(LinuxResizeEdge::East)
    );
    assert_eq!(linux_resize_edge(Point::new(300.0, 200.0), size, 6.0), None);
}

#[test]
fn ime_cursor_area_clamps_minimum_height() {
    assert_eq!(
        ime_cursor_area_logical((42.5, 18.0, 20.0)),
        (42.5, 18.0, 2.0, 20.0)
    );
    assert_eq!(
        ime_cursor_area_logical((-4.0, 10.0, 4.0)),
        (0.0, 10.0, 2.0, 12.0)
    );
}
