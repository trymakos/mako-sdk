//! Win32 user-resize helpers: edge hit testing, minimum track size and client-size conversion.

use mako_core::{Point, Size};
use windows_sys::Win32::Foundation::{LPARAM, POINT};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    HTBOTTOM, HTBOTTOMLEFT, HTBOTTOMRIGHT, HTLEFT, HTRIGHT, HTTOP, HTTOPLEFT, HTTOPRIGHT,
    MINMAXINFO,
};

pub(crate) const EDGE_DIP: f32 = 6.0;

/// Returns the Win32 hit-test code when `point` (body DIPs) lies on a resize edge or corner.
pub(crate) fn hit_test(resizable: bool, point: Point, window_size: Size) -> Option<isize> {
    if !resizable {
        return None;
    }
    let left = point.x <= EDGE_DIP;
    let right = point.x >= window_size.width - EDGE_DIP;
    let top = point.y <= EDGE_DIP;
    let bottom = point.y >= window_size.height - EDGE_DIP;
    let code = match (left, right, top, bottom) {
        (true, _, true, _) => HTTOPLEFT,
        (_, true, true, _) => HTTOPRIGHT,
        (true, _, _, true) => HTBOTTOMLEFT,
        (_, true, _, true) => HTBOTTOMRIGHT,
        (true, _, _, _) => HTLEFT,
        (_, true, _, _) => HTRIGHT,
        (_, _, true, _) => HTTOP,
        (_, _, _, true) => HTBOTTOM,
        _ => return None,
    };
    Some(code as isize)
}

/// Converts a Win32 client size in physical pixels to the body size in DIPs.
pub(crate) fn body_size_from_client(
    width_px: i32,
    height_px: i32,
    scale: f32,
    shadow_margin: f32,
) -> Size {
    let margins = shadow_margin * 2.0;
    Size::new(
        (width_px as f32 / scale - margins).max(1.0),
        (height_px as f32 / scale - margins).max(1.0),
    )
}

/// Applies the app's DIP minimum size to `WM_GETMINMAXINFO` in physical pixels.
pub(crate) fn apply_min_size(lparam: LPARAM, min_body: Size, scale: f32, shadow_margin: f32) {
    if lparam == 0 {
        return;
    }
    // SAFETY: `WM_GETMINMAXINFO` passes a valid `MINMAXINFO` pointer in `lparam`.
    let info = lparam as *mut MINMAXINFO;
    if info.is_null() {
        return;
    }
    let margins = shadow_margin * 2.0;
    let width = ((min_body.width.max(1.0) + margins) * scale)
        .round()
        .max(1.0) as i32;
    let height = ((min_body.height.max(1.0) + margins) * scale)
        .round()
        .max(1.0) as i32;
    // SAFETY: `info` points to the `MINMAXINFO` supplied by Windows for this message.
    unsafe {
        (*info).ptMinTrackSize = POINT {
            x: width,
            y: height,
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edges_and_corners_map_to_win32_hit_codes() {
        let size = Size::new(400.0, 300.0);
        assert_eq!(hit_test(false, Point::new(1.0, 1.0), size), None);
        assert_eq!(
            hit_test(true, Point::new(1.0, 150.0), size),
            Some(HTLEFT as isize)
        );
        assert_eq!(
            hit_test(true, Point::new(399.0, 150.0), size),
            Some(HTRIGHT as isize)
        );
        assert_eq!(
            hit_test(true, Point::new(200.0, 1.0), size),
            Some(HTTOP as isize)
        );
        assert_eq!(
            hit_test(true, Point::new(200.0, 299.0), size),
            Some(HTBOTTOM as isize)
        );
        assert_eq!(hit_test(true, Point::new(200.0, 150.0), size), None);
        assert_eq!(
            hit_test(true, Point::new(1.0, 1.0), size),
            Some(HTTOPLEFT as isize)
        );
        assert_eq!(
            hit_test(true, Point::new(399.0, 1.0), size),
            Some(HTTOPRIGHT as isize)
        );
        assert_eq!(
            hit_test(true, Point::new(1.0, 299.0), size),
            Some(HTBOTTOMLEFT as isize)
        );
        assert_eq!(
            hit_test(true, Point::new(399.0, 299.0), size),
            Some(HTBOTTOMRIGHT as isize)
        );
    }

    #[test]
    fn client_size_converts_to_body_size_with_shadow_and_dpi() {
        assert_eq!(
            body_size_from_client(600, 400, 1.0, 20.0),
            Size::new(560.0, 360.0)
        );
        assert_eq!(
            body_size_from_client(800, 600, 2.0, 20.0),
            Size::new(360.0, 260.0)
        );
    }

    #[test]
    fn min_track_size_includes_shadow_margin_and_dpi() {
        let mut info: MINMAXINFO = unsafe { std::mem::zeroed() };
        apply_min_size(
            (&mut info as *mut MINMAXINFO) as LPARAM,
            Size::new(300.0, 200.0),
            1.5,
            20.0,
        );
        assert_eq!((info.ptMinTrackSize.x, info.ptMinTrackSize.y), (510, 360));
    }
}
