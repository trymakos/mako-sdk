//! Builds the modal sheet overlay and manages initial sheet focus.

use std::collections::HashMap;

use mako_core::{Edges, Rect, Size};
use mako_theme::{SurfaceRole, ThemeSpec};

use crate::MakoApp;
use crate::element::{Element, LayoutStyle};
use crate::layout::resolve_tree;
use crate::resolved::{ResolvedKind, ResolvedNode, ResolvedTree, SheetGeometry};
use crate::runtime::UiSession;
use crate::sheet::Sheet;

/// Appends the modal sheet's card and backdrop nodes after the normal frame.
pub(crate) fn attach_sheet<M: Clone>(
    tree: &mut ResolvedTree<M>,
    sheet: Option<Sheet<M>>,
    theme: &ThemeSpec,
) -> Option<M> {
    let sheet = sheet?;
    let dismiss = sheet.dismiss.clone();
    let main_width = tree.window_size.width;
    let width = sheet.width.max(120.0).min((main_width - 24.0).max(120.0));
    let body = Element::vstack(vec![sheet.content])
        .style(
            LayoutStyle::default()
                .width(width)
                .padding(Edges::all(18.0))
                .gap(12.0),
        )
        .into_element();
    let card = Element::panel(SurfaceRole::Popup, body).into_element();
    let overlay = resolve_tree(&card, theme, None, 0.0, 1.0, Size::ZERO, &HashMap::new());
    let sheet_size = overlay.window_size;
    let x = ((tree.window_size.width - sheet_size.width) * 0.5).max(0.0);
    let y = ((tree.window_size.height - sheet_size.height) * 0.5).max(0.0);
    let first_node = tree.nodes.len();
    tree.nodes.push(ResolvedNode {
        rect: Rect::new(0.0, 0.0, tree.window_size.width, tree.window_size.height),
        in_sidebar_body: false,
        scroll_clip: None,
        kind: ResolvedKind::SheetBackdrop,
    });
    for mut node in overlay.nodes {
        node.rect.x += x;
        node.rect.y += y;
        node.in_sidebar_body = false;
        if let Some(clip) = &mut node.scroll_clip {
            clip.x += x;
            clip.y += y;
        }
        tree.nodes.push(node);
    }
    tree.sheet = Some(SheetGeometry {
        bounds: Rect::new(x, y, sheet_size.width, sheet_size.height),
        first_node,
    });
    Some(dismiss)
}

impl<A: MakoApp> UiSession<A> {
    /// When a sheet is open and focus is not already inside it, focus its first control.
    pub(crate) fn enter_sheet_focus(&mut self) {
        if self.resolved_tree().sheet.is_some()
            && self.focus_id.is_none()
            && let Some(id) = self.focusable_ids().first().cloned()
        {
            self.focus_id = Some(id);
            self.sync_text_edit_with_focus();
        }
    }
}
