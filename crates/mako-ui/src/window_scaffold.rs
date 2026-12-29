//! Builders for the window scaffold slots (toolbar, sidebar, inspector, status bar).

use crate::element::{Element, WindowScaffold};
use crate::events::ContextMenu;

impl<M> WindowScaffold<M> {
    pub fn new(title: impl Into<String>, content: Element<M>) -> Self {
        Self {
            title: title.into(),
            toolbar: None,
            header_left: None,
            header_right: None,
            sidebar_header: None,
            sidebar: None,
            sidebar_width: 220.0,
            content: Box::new(content),
            inspector: None,
            status_bar: None,
            context_menu: None,
        }
    }

    pub fn toolbar(mut self, el: Element<M>) -> Self {
        self.toolbar = Some(Box::new(el));
        self
    }

    pub fn header_left(mut self, el: Element<M>) -> Self {
        self.header_left = Some(Box::new(el));
        self
    }

    pub fn header_right(mut self, el: Element<M>) -> Self {
        self.header_right = Some(Box::new(el));
        self
    }

    pub fn sidebar_header(mut self, el: Element<M>) -> Self {
        self.sidebar_header = Some(Box::new(el));
        self
    }

    pub fn sidebar(mut self, width: f32, el: Element<M>) -> Self {
        self.sidebar_width = width;
        self.sidebar = Some(Box::new(el));
        self
    }

    /// Add a right-hand inspector column beside the content.
    pub fn inspector(mut self, el: Element<M>) -> Self {
        self.inspector = Some(Box::new(el));
        self
    }

    /// Add a bottom status bar below the content and inspector.
    pub fn status_bar(mut self, el: Element<M>) -> Self {
        self.status_bar = Some(Box::new(el));
        self
    }

    pub fn context_menu(mut self, menu: ContextMenu<M>) -> Self {
        self.context_menu = Some(menu);
        self
    }
}
