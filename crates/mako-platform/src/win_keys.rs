use std::cell::Cell;

use mako_ui::{Key, KeyEvent, Modifiers};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, VK_BACK, VK_CONTROL, VK_DELETE, VK_DOWN, VK_END, VK_ESCAPE, VK_HOME, VK_LEFT,
    VK_MENU, VK_RETURN, VK_RIGHT, VK_SHIFT, VK_TAB, VK_UP,
};

pub(crate) fn current_modifiers() -> Modifiers {
    // SAFETY: Queries keyboard modifier state on the current UI thread.
    unsafe {
        Modifiers {
            ctrl: (GetKeyState(i32::from(VK_CONTROL)) as u16 & 0x8000) != 0,
            shift: (GetKeyState(i32::from(VK_SHIFT)) as u16 & 0x8000) != 0,
            alt: (GetKeyState(i32::from(VK_MENU)) as u16 & 0x8000) != 0,
            meta: false,
        }
    }
}

pub(crate) fn map_keydown(vk: u16, modifiers: Modifiers) -> Option<KeyEvent> {
    // Exclude AltGr (Ctrl+Alt on Windows) from shortcut interception.
    if modifiers.ctrl && !modifiers.alt {
        let ch = match vk {
            0x41 => Some("a"),
            0x31 => Some("1"),
            0x32 => Some("2"),
            0x33 => Some("3"),
            0x43 => Some("c"),
            0x48 => Some("h"),
            0x56 => Some("v"),
            0x58 => Some("x"),
            _ => None,
        };
        if let Some(s) = ch {
            return Some(KeyEvent {
                key: Key::Character(s.to_string()),
                modifiers,
            });
        }
    }
    let key = match vk {
        VK_RETURN => Key::Enter,
        VK_ESCAPE => Key::Escape,
        VK_BACK => Key::Backspace,
        VK_DELETE => Key::Delete,
        VK_TAB => Key::Tab,
        VK_UP => Key::ArrowUp,
        VK_DOWN => Key::ArrowDown,
        VK_LEFT => Key::ArrowLeft,
        VK_RIGHT => Key::ArrowRight,
        VK_HOME => Key::Home,
        VK_END => Key::End,
        _ => return None,
    };
    Some(KeyEvent { key, modifiers })
}

pub(crate) fn map_char(code_unit: u32, modifiers: Modifiers) -> Option<KeyEvent> {
    // Allow AltGr (Ctrl+Alt) printable characters such as `/` on pt-BR ABNT2 keyboards.
    if (modifiers.ctrl && !modifiers.alt) || code_unit < 0x20 {
        HIGH_SURROGATE.set(0);
        return None;
    }
    if (0xD800..=0xDBFF).contains(&code_unit) {
        HIGH_SURROGATE.set(code_unit);
        return None;
    }
    if (0xDC00..=0xDFFF).contains(&code_unit) {
        let high = HIGH_SURROGATE.replace(0);
        if high != 0 {
            let scalar = 0x10000 + ((high - 0xD800) << 10) + (code_unit - 0xDC00);
            if let Some(ch) = char::from_u32(scalar) {
                return Some(KeyEvent {
                    key: Key::Character(ch.to_string()),
                    modifiers,
                });
            }
        }
        return None;
    }
    HIGH_SURROGATE.set(0);
    let ch = char::from_u32(code_unit)?;
    Some(KeyEvent {
        key: Key::Character(ch.to_string()),
        modifiers,
    })
}

thread_local! {
    static HIGH_SURROGATE: Cell<u32> = const { Cell::new(0) };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn surrogate_pairs_combine_into_one_character() {
        let modifiers = Modifiers::default();
        assert!(map_char(0xD83D, modifiers).is_none());
        let event = map_char(0xDE00, modifiers).expect("low surrogate");
        assert_eq!(event.key, Key::Character("😀".into()));
    }

    #[test]
    fn bmp_characters_and_controls_are_unchanged() {
        let modifiers = Modifiers::default();
        let event = map_char(u32::from('é'), modifiers).expect("é");
        assert_eq!(event.key, Key::Character("é".into()));
        assert!(map_char(0x07, modifiers).is_none());
    }
}
