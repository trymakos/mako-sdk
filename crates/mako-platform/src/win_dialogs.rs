//! Native Open/Save file dialogs through `GetOpenFileNameW` / `GetSaveFileNameW`.

use std::mem::size_of;
use std::ptr::null;

use mako_ui::{FileDialogMode, FileDialogRequest, FileFilter};
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::Controls::Dialogs::{
    GetOpenFileNameW, GetSaveFileNameW, OFN_EXPLORER, OFN_FILEMUSTEXIST, OFN_NOCHANGEDIR,
    OFN_OVERWRITEPROMPT, OFN_PATHMUSTEXIST, OPENFILENAMEW,
};

/// Shows a modal native dialog owned by `hwnd`. Must be called on the UI thread with no
/// `RefCell` borrow held (the dialog runs a nested message loop). Returns `None` on cancel/error.
pub(crate) fn show(hwnd: HWND, request: &FileDialogRequest) -> Option<String> {
    let title = wide_null(&request.title);
    let filter = filter_wide(&request.filters);
    let mut file = vec![0u16; 32_768];
    if let Some(name) = &request.suggested_name {
        let units: Vec<u16> = name
            .encode_utf16()
            .take(file.len().saturating_sub(1))
            .collect();
        file[..units.len()].copy_from_slice(&units);
    }

    let mut ofn = OPENFILENAMEW {
        lStructSize: size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: hwnd,
        lpstrFilter: if filter.is_empty() {
            null()
        } else {
            filter.as_ptr()
        },
        nFilterIndex: 1,
        lpstrFile: file.as_mut_ptr(),
        nMaxFile: file.len() as u32,
        lpstrTitle: title.as_ptr(),
        Flags: OFN_EXPLORER
            | OFN_PATHMUSTEXIST
            | OFN_NOCHANGEDIR
            | match request.mode {
                FileDialogMode::Open => OFN_FILEMUSTEXIST,
                FileDialogMode::Save => OFN_OVERWRITEPROMPT,
            },
        ..Default::default()
    };

    // SAFETY: Called on the UI thread with no borrows held; all wide buffers and the
    // `OPENFILENAMEW` outlive the modal call, and Windows writes only into `file`.
    let accepted = unsafe {
        match request.mode {
            FileDialogMode::Open => GetOpenFileNameW(&mut ofn),
            FileDialogMode::Save => GetSaveFileNameW(&mut ofn),
        }
    };
    if accepted == 0 {
        return None;
    }
    let end = file
        .iter()
        .position(|&unit| unit == 0)
        .unwrap_or(file.len());
    if end == 0 {
        return None;
    }
    Some(String::from_utf16_lossy(&file[..end]))
}

fn wide_null(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Builds the double-null-terminated filter list Win32 expects.
fn filter_wide(filters: &[FileFilter]) -> Vec<u16> {
    let mut out = Vec::new();
    for filter in filters {
        out.extend(filter.name.encode_utf16().filter(|unit| *unit != 0));
        out.push(0);
        out.extend(filter.pattern.encode_utf16().filter(|unit| *unit != 0));
        out.push(0);
    }
    if !filters.is_empty() {
        out.push(0);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filter_list_is_double_null_terminated() {
        let filters = vec![
            FileFilter::new("Text files", "*.txt"),
            FileFilter::new("All files", "*.*"),
        ];
        let expected: Vec<u16> = "Text files\0*.txt\0All files\0*.*\0\0"
            .encode_utf16()
            .collect();
        assert_eq!(filter_wide(&filters), expected);
        assert!(filter_wide(&[]).is_empty());
    }

    #[test]
    fn title_is_wide_and_null_terminated() {
        assert_eq!(
            wide_null("Abrir"),
            "Abrir\0".encode_utf16().collect::<Vec<_>>()
        );
    }
}
