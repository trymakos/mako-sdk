//! Modal sheet declaration shown above the window content.

use crate::element::Element;

/// A modal sheet: a centered card with padding and a surrounding dimmed backdrop.
///
/// While present, pointer, keyboard focus and the accessibility tree are limited to the
/// sheet; clicking the backdrop or pressing Escape dispatches `dismiss`.
#[derive(Debug, Clone)]
pub struct Sheet<M> {
    pub id: String,
    pub width: f32,
    pub content: Element<M>,
    pub dismiss: M,
}

impl<M> Sheet<M> {
    pub fn new(id: impl Into<String>, width: f32, content: Element<M>, dismiss: M) -> Self {
        Self {
            id: id.into(),
            width,
            content,
            dismiss,
        }
    }
}
