//! Pure cross-platform helpers for the Linux host (unit-tested on all platforms).

use mako_core::{MotionPreference, Point, Size};
use mako_ui::{FileDialogMode, FileDialogRequest};

/// Supported desktop file-dialog CLI helpers on Linux when portals are not bound directly.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinuxDialogTool {
    Zenity,
    Kdialog,
}

/// Borderless window resize edges and corners mapped onto `winit::window::ResizeDirection`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinuxResizeEdge {
    North,
    South,
    East,
    West,
    NorthEast,
    NorthWest,
    SouthEast,
    SouthWest,
}

fn space_separated_patterns(pattern: &str) -> String {
    pattern
        .split(';')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Builds CLI arguments for `zenity` or `kdialog` from a `FileDialogRequest`.
pub fn build_dialog_args(req: &FileDialogRequest, tool: LinuxDialogTool) -> Vec<String> {
    let mut args = Vec::new();
    match tool {
        LinuxDialogTool::Zenity => {
            args.push("--file-selection".into());
            if req.mode == FileDialogMode::Save {
                args.push("--save".into());
                args.push("--confirm-overwrite".into());
            }
            if !req.title.is_empty() {
                args.push(format!("--title={}", req.title));
            }
            if let Some(name) = &req.suggested_name
                && !name.is_empty()
            {
                args.push(format!("--filename={name}"));
            }
            for filter in &req.filters {
                let patterns = space_separated_patterns(&filter.pattern);
                if !patterns.is_empty() {
                    args.push(format!("--file-filter={} | {patterns}", filter.name));
                }
            }
        }
        LinuxDialogTool::Kdialog => {
            if !req.title.is_empty() {
                args.push("--title".into());
                args.push(req.title.clone());
            }
            args.push(match req.mode {
                FileDialogMode::Open => "--getopenfilename".into(),
                FileDialogMode::Save => "--getsavefilename".into(),
            });
            args.push(
                req.suggested_name
                    .as_deref()
                    .filter(|name| !name.is_empty())
                    .unwrap_or(".")
                    .to_string(),
            );
            if !req.filters.is_empty() {
                let spec = req
                    .filters
                    .iter()
                    .filter_map(|f| {
                        let patterns = space_separated_patterns(&f.pattern);
                        (!patterns.is_empty()).then(|| format!("{patterns} | {}", f.name))
                    })
                    .collect::<Vec<_>>()
                    .join("\n");
                if !spec.is_empty() {
                    args.push(spec);
                }
            }
        }
    }
    args
}

/// Parses stdout from `zenity` or `kdialog`; non-zero exit or empty text means cancelled.
pub fn parse_dialog_output(status_ok: bool, stdout: &str) -> Option<String> {
    if !status_ok {
        return None;
    }
    let trimmed = stdout.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_string())
}

/// Resolves Linux reduced-motion preference from env override, GTK env, or `gsettings` output.
pub fn parse_reduced_motion(
    mako_env: Option<&str>,
    gtk_env: Option<&str>,
    gsettings_out: Option<&str>,
) -> MotionPreference {
    if let Some(val) = mako_env.map(str::trim) {
        let lower = val.to_ascii_lowercase();
        if matches!(lower.as_str(), "1" | "true" | "yes" | "on") {
            return MotionPreference::Reduced;
        }
        if matches!(lower.as_str(), "0" | "false" | "no" | "off") {
            return MotionPreference::Standard;
        }
    }
    if let Some(val) = gtk_env.map(str::trim) {
        let lower = val.to_ascii_lowercase();
        if matches!(lower.as_str(), "0" | "false" | "no" | "off") {
            return MotionPreference::Reduced;
        }
    }
    if let Some(out) = gsettings_out
        && out.trim().eq_ignore_ascii_case("false")
    {
        return MotionPreference::Reduced;
    }
    MotionPreference::Standard
}

/// Detects whether `point` lies on a borderless window's outer resize band.
pub fn linux_resize_edge(point: Point, size: Size, edge_dip: f32) -> Option<LinuxResizeEdge> {
    if size.width <= 0.0 || size.height <= 0.0 {
        return None;
    }
    let left = point.x >= 0.0 && point.x <= edge_dip;
    let right = point.x <= size.width && point.x >= size.width - edge_dip;
    let top = point.y >= 0.0 && point.y <= edge_dip;
    let bottom = point.y <= size.height && point.y >= size.height - edge_dip;
    match (left, right, top, bottom) {
        (true, _, true, _) => Some(LinuxResizeEdge::NorthWest),
        (_, true, true, _) => Some(LinuxResizeEdge::NorthEast),
        (true, _, _, true) => Some(LinuxResizeEdge::SouthWest),
        (_, true, _, true) => Some(LinuxResizeEdge::SouthEast),
        (true, _, _, _) => Some(LinuxResizeEdge::West),
        (_, true, _, _) => Some(LinuxResizeEdge::East),
        (_, _, true, _) => Some(LinuxResizeEdge::North),
        (_, _, _, true) => Some(LinuxResizeEdge::South),
        _ => None,
    }
}

/// Converts `(x, y, height)` body DIPs into `(x, y, width, height)` for `set_ime_cursor_area`.
pub fn ime_cursor_area_logical(caret: (f32, f32, f32)) -> (f64, f64, f64, f64) {
    let (x, y, height) = caret;
    (
        f64::from(x.max(0.0)),
        f64::from(y.max(0.0)),
        2.0,
        f64::from(height.max(12.0)),
    )
}

#[cfg(not(windows))]
pub(crate) fn detect_linux_reduced_motion() -> MotionPreference {
    let mako_env = std::env::var("MAKO_REDUCED_MOTION").ok();
    let gtk_env = std::env::var("GTK_ENABLE_ANIMATIONS").ok();
    let gsettings = if mako_env.is_none() && gtk_env.is_none() {
        std::process::Command::new("gsettings")
            .args(["get", "org.gnome.desktop.interface", "enable-animations"])
            .output()
            .ok()
            .filter(|out| out.status.success())
            .and_then(|out| String::from_utf8(out.stdout).ok())
    } else {
        None
    };
    parse_reduced_motion(
        mako_env.as_deref(),
        gtk_env.as_deref(),
        gsettings.as_deref(),
    )
}

#[cfg(not(windows))]
pub(crate) fn show_linux_file_dialog(req: &FileDialogRequest) -> Option<String> {
    for (bin, tool) in [
        ("zenity", LinuxDialogTool::Zenity),
        ("kdialog", LinuxDialogTool::Kdialog),
    ] {
        let args = build_dialog_args(req, tool);
        if let Ok(output) = std::process::Command::new(bin).args(&args).output() {
            let stdout = String::from_utf8_lossy(&output.stdout);
            return parse_dialog_output(output.status.success(), &stdout);
        }
    }
    None
}
