//! IME reducer: preedit, commit, cancel and focus-loss composition handling.

use crate::MakoApp;
use crate::runtime::UiSession;

use super::{FIELD_PADDING_X, char_len, slice_chars, text_width};

impl<A: MakoApp> UiSession<A> {
    /// Sets the in-progress IME composition text (not yet committed to the value).
    pub fn set_ime_preedit(&mut self, text: String) -> bool {
        if self.focused_field_info().is_none() {
            return false;
        }
        if self.text_edit.is_none() {
            self.sync_text_edit_with_focus();
        }
        let Some(edit) = self.text_edit.as_mut() else {
            return false;
        };
        edit.preedit = text;
        true
    }

    /// Cancels an active composition without changing the committed value.
    pub fn cancel_ime_preedit(&mut self) -> bool {
        let Some(edit) = self.text_edit.as_mut() else {
            return false;
        };
        let had = !edit.preedit.is_empty();
        edit.preedit.clear();
        had
    }

    /// Commits IME result text at the caret (replacing a selection) and clears the preedit.
    pub fn commit_ime_text(&mut self, text: &str) -> bool {
        let Some(info) = self.focused_field_info() else {
            return false;
        };
        if self.text_edit.is_none() {
            self.sync_text_edit_with_focus();
        }
        self.replace_selection(&info, text)
    }

    /// Commits any in-progress preedit; used before focus moves away from a field.
    pub fn finish_ime_composition(&mut self) -> bool {
        let Some(preedit) = self.text_edit.as_ref().map(|edit| edit.preedit.clone()) else {
            return false;
        };
        if preedit.is_empty() {
            return false;
        }
        self.commit_ime_text(&preedit)
    }

    pub fn ime_preedit(&self) -> Option<&str> {
        self.text_edit.as_ref().map(|edit| edit.preedit.as_str())
    }

    /// Caret position in body DIPs as `(x, top_y, text_height)` for IME composition windows.
    pub fn ime_caret_point(&self) -> Option<(f32, f32, f32)> {
        let info = self.focused_field_info()?;
        let len = char_len(&info.value);
        let prefix = if let Some(edit) = self.text_edit.as_ref() {
            if edit.preedit.is_empty() {
                slice_chars(&info.value, 0, edit.caret.min(len))
            } else {
                let start = edit.anchor.min(edit.caret).min(len);
                let mut text = slice_chars(&info.value, 0, start);
                text.push_str(&edit.preedit);
                text
            }
        } else {
            info.value.clone()
        };
        let x = info.rect.x + FIELD_PADDING_X + text_width(&prefix, info.font_size);
        let y = info.rect.y + 6.0;
        let height = (info.rect.height - 12.0).max(1.0);
        Some((x, y, height))
    }
}
