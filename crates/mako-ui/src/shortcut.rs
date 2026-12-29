//! Keyboard accelerator matching for canonical menu shortcuts.
//!
//! Shortcut strings come from `MenuItem::shortcut` (for example `Ctrl+Shift+S`,
//! `Del` or `⌘K`). An enabled action with a matching shortcut runs while the
//! menu is closed, the same way a native menu accelerator does.

use crate::events::{ContextMenu, Key, KeyEvent, MenuItem, Modifiers};

impl<M: Clone> ContextMenu<M> {
    /// Returns the enabled action whose shortcut matches `event`.
    pub fn accelerator(&self, event: &KeyEvent) -> Option<M> {
        self.items.iter().find_map(|item| match item {
            MenuItem::Action {
                shortcut: Some(shortcut),
                enabled: true,
                on_select,
                ..
            } if shortcut_matches(shortcut, event) => Some(on_select.clone()),
            _ => None,
        })
    }
}

pub(crate) fn shortcut_matches(shortcut: &str, event: &KeyEvent) -> bool {
    let Some((modifiers, key)) = parse_shortcut(shortcut) else {
        return false;
    };
    modifiers == event.modifiers && key_matches(&key, &event.key)
}

fn parse_shortcut(shortcut: &str) -> Option<(Modifiers, String)> {
    let shortcut = shortcut.trim();
    if shortcut.is_empty() {
        return None;
    }
    let mut modifiers = Modifiers::default();
    let mut key = String::new();
    if shortcut
        .chars()
        .any(|ch| matches!(ch, '⌘' | '⇧' | '⌥' | '⌃'))
    {
        for ch in shortcut.chars() {
            match ch {
                '⌘' => modifiers.meta = true,
                '⇧' => modifiers.shift = true,
                '⌥' => modifiers.alt = true,
                '⌃' => modifiers.ctrl = true,
                ch if ch.is_whitespace() => {}
                ch => key.push(ch),
            }
        }
    } else {
        for part in shortcut.split('+') {
            let token = part.trim();
            if token.is_empty() {
                continue;
            }
            match token.to_ascii_lowercase().as_str() {
                "ctrl" | "control" | "ctl" => modifiers.ctrl = true,
                "shift" => modifiers.shift = true,
                "alt" | "option" | "opt" => modifiers.alt = true,
                "cmd" | "command" | "meta" | "super" | "win" => modifiers.meta = true,
                _ => {
                    if !key.is_empty() {
                        return None;
                    }
                    key.push_str(token);
                }
            }
        }
    }
    if key.is_empty() {
        return None;
    }
    Some((modifiers, key))
}

fn key_matches(token: &str, key: &Key) -> bool {
    let token_lower = token.to_lowercase();
    match key {
        Key::Character(text) => {
            if token_lower == "space" {
                return text == " ";
            }
            token.chars().count() == 1 && token_lower == text.to_lowercase()
        }
        Key::Enter => matches!(token_lower.as_str(), "enter" | "return"),
        Key::Escape => matches!(token_lower.as_str(), "esc" | "escape"),
        Key::Backspace => token_lower == "backspace",
        Key::Delete => matches!(token_lower.as_str(), "del" | "delete"),
        Key::Tab => token_lower == "tab",
        Key::ArrowUp => matches!(token_lower.as_str(), "up" | "arrowup"),
        Key::ArrowDown => matches!(token_lower.as_str(), "down" | "arrowdown"),
        Key::ArrowLeft => matches!(token_lower.as_str(), "left" | "arrowleft"),
        Key::ArrowRight => matches!(token_lower.as_str(), "right" | "arrowright"),
        Key::Home => token_lower == "home",
        Key::End => token_lower == "end",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(key: Key, modifiers: Modifiers) -> KeyEvent {
        KeyEvent { key, modifiers }
    }

    #[test]
    fn parses_ctrl_shift_del_and_symbol_chords() {
        let ctrl_shift = Modifiers {
            ctrl: true,
            shift: true,
            ..Modifiers::default()
        };
        assert!(shortcut_matches(
            "Ctrl+Shift+S",
            &event(Key::Character("S".into()), ctrl_shift)
        ));
        assert!(shortcut_matches(
            "del",
            &event(Key::Delete, Modifiers::default())
        ));
        assert!(shortcut_matches(
            "⌘K",
            &event(
                Key::Character("k".into()),
                Modifiers {
                    meta: true,
                    ..Modifiers::default()
                }
            )
        ));
    }

    #[test]
    fn requires_exact_modifiers_and_a_key() {
        let ctrl = Modifiers {
            ctrl: true,
            ..Modifiers::default()
        };
        assert!(!shortcut_matches(
            "Ctrl+N",
            &event(Key::Character("n".into()), Modifiers::default())
        ));
        assert!(!shortcut_matches(
            "Ctrl+N",
            &event(
                Key::Character("n".into()),
                Modifiers {
                    ctrl: true,
                    shift: true,
                    ..Modifiers::default()
                }
            )
        ));
        assert!(!shortcut_matches(
            "Ctrl+",
            &event(Key::Character("n".into()), ctrl)
        ));
        assert!(!shortcut_matches(
            "F5",
            &event(Key::Character("F5".into()), Modifiers::default())
        ));
    }
}
