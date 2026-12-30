//! Single-line text editing state, keyboard/clipboard handling and the IME reducer.

mod ime;

use mako_core::{Point, Rect};

use crate::MakoApp;
use crate::events::{Command, Key, KeyEvent};
use crate::resolved::ResolvedKind;
use crate::runtime::UiSession;

/// Horizontal text inset in DIPs, shared with the field painter.
pub(crate) const FIELD_PADDING_X: f32 = 10.0;

/// Editing state for the focused text field, in Unicode scalar indices.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TextEditState {
    pub(crate) field_id: String,
    pub(crate) anchor: usize,
    pub(crate) caret: usize,
    pub(crate) preedit: String,
}

/// Borrowed view of the focused field used by painting.
#[derive(Debug, Clone, Copy)]
pub(crate) struct FieldEditView<'a> {
    pub(crate) field_id: &'a str,
    pub(crate) anchor: usize,
    pub(crate) caret: usize,
    pub(crate) preedit: &'a str,
}

struct FieldInfo<M> {
    id: String,
    rect: Rect,
    value: String,
    font_size: f32,
    on_change: fn(String) -> M,
}

pub(crate) fn char_len(text: &str) -> usize {
    text.chars().count()
}

fn byte_index(text: &str, char_index: usize) -> usize {
    text.char_indices()
        .nth(char_index)
        .map(|(index, _)| index)
        .unwrap_or(text.len())
}

pub(crate) fn slice_chars(text: &str, start: usize, end: usize) -> String {
    let start = byte_index(text, start);
    let end = byte_index(text, end);
    if start >= end {
        String::new()
    } else {
        text[start..end].to_string()
    }
}

fn char_width(ch: char, font_size: f32) -> f32 {
    let factor = if ch.is_ascii() {
        if ch == ' ' {
            0.34
        } else if ch.is_ascii_punctuation() {
            0.42
        } else {
            0.56
        }
    } else if (ch as u32) < 0x2E80 {
        0.56
    } else {
        1.0
    };
    factor * font_size
}

pub(crate) fn text_width(text: &str, font_size: f32) -> f32 {
    text.chars().map(|ch| char_width(ch, font_size)).sum()
}

fn caret_from_x(value: &str, x: f32, font_size: f32) -> usize {
    if x <= 0.0 {
        return 0;
    }
    let mut cursor = 0.0;
    for (index, ch) in value.chars().enumerate() {
        let width = char_width(ch, font_size);
        if x < cursor + width * 0.5 {
            return index;
        }
        cursor += width;
    }
    char_len(value)
}

fn selection_range(edit: &TextEditState, len: usize) -> (usize, usize) {
    let anchor = edit.anchor.min(len);
    let caret = edit.caret.min(len);
    (anchor.min(caret), anchor.max(caret))
}

fn selection_slice(value: &str, edit: &TextEditState) -> String {
    let len = char_len(value);
    let (start, end) = selection_range(edit, len);
    slice_chars(value, start, end)
}

impl<A: MakoApp> UiSession<A> {
    fn field_info(&self, id: &str) -> Option<FieldInfo<A::Message>> {
        self.resolved_tree()
            .interactive_nodes()
            .iter()
            .find_map(|node| match &node.kind {
                ResolvedKind::TextField {
                    id: field_id,
                    value,
                    font_size,
                    on_change,
                    ..
                } if field_id == id => Some(FieldInfo {
                    id: field_id.clone(),
                    rect: node.rect,
                    value: value.clone(),
                    font_size: *font_size,
                    on_change: *on_change,
                }),
                _ => None,
            })
    }

    fn focused_field_info(&self) -> Option<FieldInfo<A::Message>> {
        let id = self.focus_id.as_deref()?;
        self.field_info(id)
    }

    fn field_info_at(&self, point: Point) -> Option<FieldInfo<A::Message>> {
        self.resolved_tree()
            .interactive_nodes()
            .iter()
            .rev()
            .find_map(|node| match &node.kind {
                ResolvedKind::TextField {
                    id,
                    value,
                    font_size,
                    on_change,
                    ..
                } if node.rect.contains(point)
                    && node.scroll_clip.is_none_or(|vp| vp.contains(point)) =>
                {
                    Some(FieldInfo {
                        id: id.clone(),
                        rect: node.rect,
                        value: value.clone(),
                        font_size: *font_size,
                        on_change: *on_change,
                    })
                }
                _ => None,
            })
    }

    /// Keeps the editing state aligned with the current value and focused field.
    pub(crate) fn sync_text_edit_with_focus(&mut self) {
        let Some(info) = self.focused_field_info() else {
            self.text_edit = None;
            return;
        };
        let len = char_len(&info.value);
        match self.text_edit.as_mut() {
            Some(edit) if edit.field_id == info.id => {
                edit.anchor = edit.anchor.min(len);
                edit.caret = edit.caret.min(len);
            }
            _ => {
                self.text_edit = Some(TextEditState {
                    field_id: info.id,
                    anchor: len,
                    caret: len,
                    preedit: String::new(),
                });
            }
        }
    }

    /// Focuses a text field at a body-space point and places the caret near the click.
    pub(crate) fn focus_text_field_at(&mut self, point: Point) -> bool {
        let Some(info) = self.field_info_at(point) else {
            return false;
        };
        if self.focus_id.as_deref() != Some(info.id.as_str()) {
            self.finish_ime_composition();
            let value = self
                .field_info(&info.id)
                .map(|fresh| fresh.value)
                .unwrap_or(info.value.clone());
            let caret = caret_from_x(
                &value,
                point.x - info.rect.x - FIELD_PADDING_X,
                info.font_size,
            );
            self.focus_id = Some(info.id.clone());
            self.text_edit = Some(TextEditState {
                field_id: info.id,
                anchor: caret,
                caret,
                preedit: String::new(),
            });
        } else {
            let Some(edit) = self.text_edit.as_mut() else {
                return false;
            };
            let caret = caret_from_x(
                &info.value,
                point.x - info.rect.x - FIELD_PADDING_X,
                info.font_size,
            );
            edit.anchor = caret;
            edit.caret = caret;
            edit.preedit.clear();
        }
        true
    }

    fn set_caret(&mut self, target: usize, extend: bool, len: usize) {
        let Some(edit) = self.text_edit.as_mut() else {
            return;
        };
        let target = target.min(len);
        if extend {
            edit.caret = target;
        } else {
            edit.anchor = target;
            edit.caret = target;
        }
    }

    fn replace_range(
        &mut self,
        info: &FieldInfo<A::Message>,
        start: usize,
        end: usize,
        insert: &str,
    ) -> bool {
        if self.text_edit.is_none() {
            return false;
        }
        let value = &info.value;
        let len = char_len(value);
        let start = start.min(len);
        let end = end.min(len).max(start);
        let prefix = &value[..byte_index(value, start)];
        let suffix = &value[byte_index(value, end)..];
        let mut next = String::with_capacity(prefix.len() + insert.len() + suffix.len());
        next.push_str(prefix);
        next.push_str(insert);
        next.push_str(suffix);
        let caret = start + char_len(insert);
        if let Some(edit) = self.text_edit.as_mut() {
            edit.anchor = caret;
            edit.caret = caret;
            edit.preedit.clear();
        }
        self.dispatch((info.on_change)(next));
        true
    }

    fn replace_selection(&mut self, info: &FieldInfo<A::Message>, insert: &str) -> bool {
        let Some(edit) = self.text_edit.as_ref() else {
            return false;
        };
        let len = char_len(&info.value);
        let (start, end) = selection_range(edit, len);
        self.replace_range(info, start, end, insert)
    }

    fn selected_text(&self, info: &FieldInfo<A::Message>) -> Option<String> {
        let edit = self.text_edit.as_ref()?;
        let text = selection_slice(&info.value, edit);
        (!text.is_empty()).then_some(text)
    }

    pub(crate) fn field_edit_view(&self) -> Option<FieldEditView<'_>> {
        self.text_edit.as_ref().map(|edit| FieldEditView {
            field_id: &edit.field_id,
            anchor: edit.anchor,
            caret: edit.caret,
            preedit: &edit.preedit,
        })
    }

    pub(crate) fn handle_text_key(&mut self, event: &KeyEvent) -> bool {
        let Some(info) = self.focused_field_info() else {
            return false;
        };
        if self.text_edit.is_none() {
            self.sync_text_edit_with_focus();
        }
        let Some(edit) = self.text_edit.as_ref() else {
            return false;
        };
        if !edit.preedit.is_empty() {
            if event.key == Key::Escape
                && let Some(edit) = self.text_edit.as_mut()
            {
                edit.preedit.clear();
            }
            return true;
        }
        let modifiers = event.modifiers;
        let ctrl_only = modifiers.ctrl && !modifiers.alt && !modifiers.meta;
        if ctrl_only {
            match &event.key {
                Key::Character(ch) if ch.eq_ignore_ascii_case("a") => {
                    let len = char_len(&info.value);
                    if let Some(edit) = self.text_edit.as_mut() {
                        edit.anchor = 0;
                        edit.caret = len;
                    }
                    return true;
                }
                Key::Character(ch) if ch.eq_ignore_ascii_case("c") => {
                    if let Some(text) = self.selected_text(&info) {
                        self.pending_commands.push(Command::SetClipboard(text));
                    }
                    return true;
                }
                Key::Character(ch) if ch.eq_ignore_ascii_case("x") => {
                    if let Some(text) = self.selected_text(&info) {
                        self.pending_commands.push(Command::SetClipboard(text));
                        self.replace_selection(&info, "");
                    }
                    return true;
                }
                Key::Character(ch) if ch.eq_ignore_ascii_case("v") => {
                    self.pending_commands.push(Command::RequestPaste);
                    return true;
                }
                _ => return false,
            }
        }
        if modifiers.meta || (modifiers.alt && !modifiers.ctrl) {
            return false;
        }
        let len = char_len(&info.value);
        let extending = modifiers.shift;
        match &event.key {
            Key::Character(text) => {
                self.replace_selection(&info, text);
                true
            }
            Key::Backspace => {
                let (start, end) = {
                    let Some(edit) = self.text_edit.as_ref() else {
                        return false;
                    };
                    selection_range(edit, len)
                };
                if start != end {
                    self.replace_range(&info, start, end, "");
                } else if start > 0 {
                    self.replace_range(&info, start - 1, start, "");
                }
                true
            }
            Key::Delete => {
                let (start, end) = {
                    let Some(edit) = self.text_edit.as_ref() else {
                        return false;
                    };
                    selection_range(edit, len)
                };
                if start != end {
                    self.replace_range(&info, start, end, "");
                } else if start < len {
                    self.replace_range(&info, start, start + 1, "");
                }
                true
            }
            Key::ArrowLeft => {
                let Some(edit) = self.text_edit.as_ref() else {
                    return false;
                };
                let target = if !extending && edit.anchor != edit.caret {
                    edit.anchor.min(edit.caret)
                } else {
                    edit.caret.saturating_sub(1)
                };
                self.set_caret(target, extending, len);
                true
            }
            Key::ArrowRight => {
                let Some(edit) = self.text_edit.as_ref() else {
                    return false;
                };
                let target = if !extending && edit.anchor != edit.caret {
                    edit.anchor.max(edit.caret)
                } else {
                    (edit.caret + 1).min(len)
                };
                self.set_caret(target, extending, len);
                true
            }
            Key::Home => {
                self.set_caret(0, extending, len);
                true
            }
            Key::End => {
                self.set_caret(len, extending, len);
                true
            }
            _ => false,
        }
    }

    /// Routes clipboard text into the focused field, or falls back to `MakoApp::on_paste`.
    pub fn handle_clipboard_text(&mut self, text: String) -> bool {
        if let Some(info) = self.focused_field_info() {
            let clean: String = text
                .chars()
                .map(|ch| if ch == '\r' || ch == '\n' { ' ' } else { ch })
                .collect();
            return self.replace_selection(&info, &clean);
        }
        self.handle_paste(text)
    }

    fn field_id_for_a11y_node(&self, node_id: u64) -> Option<String> {
        self.resolved_tree()
            .nodes
            .iter()
            .find_map(|node| match &node.kind {
                ResolvedKind::TextField { id, .. }
                    if crate::a11y::text_input_node_id(id) == node_id =>
                {
                    Some(id.clone())
                }
                _ => None,
            })
    }

    /// UIA `SetValue`: replaces the field's text and dispatches `on_change`.
    pub fn a11y_set_value(&mut self, node_id: u64, value: &str) -> bool {
        let Some(id) = self.field_id_for_a11y_node(node_id) else {
            return false;
        };
        let Some(info) = self.field_info(&id) else {
            return false;
        };
        let new_len = char_len(value);
        if let Some(edit) = self.text_edit.as_mut()
            && edit.field_id == id
        {
            edit.anchor = new_len;
            edit.caret = new_len;
            edit.preedit.clear();
        }
        self.dispatch((info.on_change)(value.to_string()));
        true
    }

    /// UIA `SetTextSelection`: selects `anchor..focus` in character indices and focuses the field.
    pub fn a11y_set_text_selection(&mut self, node_id: u64, anchor: usize, focus: usize) -> bool {
        let Some(id) = self.field_id_for_a11y_node(node_id) else {
            return false;
        };
        let Some(info) = self.field_info(&id) else {
            return false;
        };
        let len = char_len(&info.value);
        if self.focus_id.as_deref() != Some(id.as_str()) {
            self.finish_ime_composition();
            self.focus_id = Some(id);
            self.sync_text_edit_with_focus();
        }
        let Some(edit) = self.text_edit.as_mut() else {
            return false;
        };
        edit.anchor = anchor.min(len);
        edit.caret = focus.min(len);
        edit.preedit.clear();
        true
    }
}
