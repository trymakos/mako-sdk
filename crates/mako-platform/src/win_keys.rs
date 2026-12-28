use mako_ui::{Key, KeyEvent, Modifiers};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, VK_BACK, VK_CONTROL, VK_DELETE, VK_DOWN, VK_ESCAPE, VK_MENU, VK_RETURN, VK_SHIFT,
    VK_TAB, VK_UP,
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
            0x31 => Some("1"),
            0x32 => Some("2"),
            0x33 => Some("3"),
            0x43 => Some("c"),
            0x48 => Some("h"),
            0x56 => Some("v"),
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
        _ => return None,
    };
    Some(KeyEvent { key, modifiers })
}

pub(crate) fn map_char(code_unit: u32, modifiers: Modifiers) -> Option<KeyEvent> {
    // Allow AltGr (Ctrl+Alt) printable characters such as `/` on pt-BR ABNT2 keyboards.
    if (modifiers.ctrl && !modifiers.alt) || code_unit < 0x20 {
        return None;
    }
    let ch = char::from_u32(code_unit)?;
    Some(KeyEvent {
        key: Key::Character(ch.to_string()),
        modifiers,
    })
}
