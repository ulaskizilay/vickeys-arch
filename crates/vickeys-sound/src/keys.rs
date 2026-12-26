//! Linux evdev key codes mapped to browser-style DOM codes, display labels, and
//! sound categories.
//!
//! DOM codes match the key names Mechvibes sound packs use (`KeyA`, `Space`,
//! `ShiftLeft`, …), so a pack's `definitions` map can be applied directly.

use evdev::KeyCode;

/// Coarse key group that selects a synthesized switch sound.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KeyCategory {
    Letter,
    Digit,
    Punctuation,
    Space,
    Enter,
    Backspace,
    Tab,
    Escape,
    Modifier,
    Function,
    Navigation,
    Numpad,
    Other,
}

/// Static description of a physical key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyInfo {
    /// Linux input event code (`KEY_*`).
    pub code: u16,
    /// Browser DOM code, also the Mechvibes soundpack key name.
    pub dom: &'static str,
    /// Short label used by the on-screen keyboard.
    pub label: &'static str,
    /// Sound group for synthesized packs.
    pub category: KeyCategory,
}

const fn key(
    code: KeyCode,
    dom: &'static str,
    label: &'static str,
    category: KeyCategory,
) -> KeyInfo {
    KeyInfo {
        code: code.code(),
        dom,
        label,
        category,
    }
}

use KeyCategory::{
    Backspace, Digit, Enter, Escape, Function, Letter, Modifier, Navigation, Numpad, Other,
    Punctuation, Space, Tab,
};

/// Supported keys, sorted by Linux key code.
pub static KEY_TABLE: &[KeyInfo] = &[
    key(KeyCode::KEY_ESC, "Escape", "Esc", Escape),
    key(KeyCode::KEY_1, "Digit1", "1", Digit),
    key(KeyCode::KEY_2, "Digit2", "2", Digit),
    key(KeyCode::KEY_3, "Digit3", "3", Digit),
    key(KeyCode::KEY_4, "Digit4", "4", Digit),
    key(KeyCode::KEY_5, "Digit5", "5", Digit),
    key(KeyCode::KEY_6, "Digit6", "6", Digit),
    key(KeyCode::KEY_7, "Digit7", "7", Digit),
    key(KeyCode::KEY_8, "Digit8", "8", Digit),
    key(KeyCode::KEY_9, "Digit9", "9", Digit),
    key(KeyCode::KEY_0, "Digit0", "0", Digit),
    key(KeyCode::KEY_MINUS, "Minus", "-", Punctuation),
    key(KeyCode::KEY_EQUAL, "Equal", "=", Punctuation),
    key(KeyCode::KEY_BACKSPACE, "Backspace", "Bksp", Backspace),
    key(KeyCode::KEY_TAB, "Tab", "Tab", Tab),
    key(KeyCode::KEY_Q, "KeyQ", "Q", Letter),
    key(KeyCode::KEY_W, "KeyW", "W", Letter),
    key(KeyCode::KEY_E, "KeyE", "E", Letter),
    key(KeyCode::KEY_R, "KeyR", "R", Letter),
    key(KeyCode::KEY_T, "KeyT", "T", Letter),
    key(KeyCode::KEY_Y, "KeyY", "Y", Letter),
    key(KeyCode::KEY_U, "KeyU", "U", Letter),
    key(KeyCode::KEY_I, "KeyI", "I", Letter),
    key(KeyCode::KEY_O, "KeyO", "O", Letter),
    key(KeyCode::KEY_P, "KeyP", "P", Letter),
    key(KeyCode::KEY_LEFTBRACE, "BracketLeft", "[", Punctuation),
    key(KeyCode::KEY_RIGHTBRACE, "BracketRight", "]", Punctuation),
    key(KeyCode::KEY_ENTER, "Enter", "Enter", Enter),
    key(KeyCode::KEY_LEFTCTRL, "ControlLeft", "Ctrl", Modifier),
    key(KeyCode::KEY_A, "KeyA", "A", Letter),
    key(KeyCode::KEY_S, "KeyS", "S", Letter),
    key(KeyCode::KEY_D, "KeyD", "D", Letter),
    key(KeyCode::KEY_F, "KeyF", "F", Letter),
    key(KeyCode::KEY_G, "KeyG", "G", Letter),
    key(KeyCode::KEY_H, "KeyH", "H", Letter),
    key(KeyCode::KEY_J, "KeyJ", "J", Letter),
    key(KeyCode::KEY_K, "KeyK", "K", Letter),
    key(KeyCode::KEY_L, "KeyL", "L", Letter),
    key(KeyCode::KEY_SEMICOLON, "Semicolon", ";", Punctuation),
    key(KeyCode::KEY_APOSTROPHE, "Quote", "'", Punctuation),
    key(KeyCode::KEY_GRAVE, "Backquote", "`", Punctuation),
    key(KeyCode::KEY_LEFTSHIFT, "ShiftLeft", "Shift", Modifier),
    key(KeyCode::KEY_BACKSLASH, "Backslash", "\\", Punctuation),
    key(KeyCode::KEY_Z, "KeyZ", "Z", Letter),
    key(KeyCode::KEY_X, "KeyX", "X", Letter),
    key(KeyCode::KEY_C, "KeyC", "C", Letter),
    key(KeyCode::KEY_V, "KeyV", "V", Letter),
    key(KeyCode::KEY_B, "KeyB", "B", Letter),
    key(KeyCode::KEY_N, "KeyN", "N", Letter),
    key(KeyCode::KEY_M, "KeyM", "M", Letter),
    key(KeyCode::KEY_COMMA, "Comma", ",", Punctuation),
    key(KeyCode::KEY_DOT, "Period", ".", Punctuation),
    key(KeyCode::KEY_SLASH, "Slash", "/", Punctuation),
    key(KeyCode::KEY_RIGHTSHIFT, "ShiftRight", "Shift", Modifier),
    key(KeyCode::KEY_KPASTERISK, "NumpadMultiply", "*", Numpad),
    key(KeyCode::KEY_LEFTALT, "AltLeft", "Alt", Modifier),
    key(KeyCode::KEY_SPACE, "Space", "Space", Space),
    key(KeyCode::KEY_CAPSLOCK, "CapsLock", "Caps", Modifier),
    key(KeyCode::KEY_F1, "F1", "F1", Function),
    key(KeyCode::KEY_F2, "F2", "F2", Function),
    key(KeyCode::KEY_F3, "F3", "F3", Function),
    key(KeyCode::KEY_F4, "F4", "F4", Function),
    key(KeyCode::KEY_F5, "F5", "F5", Function),
    key(KeyCode::KEY_F6, "F6", "F6", Function),
    key(KeyCode::KEY_F7, "F7", "F7", Function),
    key(KeyCode::KEY_F8, "F8", "F8", Function),
    key(KeyCode::KEY_F9, "F9", "F9", Function),
    key(KeyCode::KEY_F10, "F10", "F10", Function),
    key(KeyCode::KEY_NUMLOCK, "NumLock", "Num", Modifier),
    key(KeyCode::KEY_SCROLLLOCK, "ScrollLock", "ScrLk", Modifier),
    key(KeyCode::KEY_KP7, "Numpad7", "7", Numpad),
    key(KeyCode::KEY_KP8, "Numpad8", "8", Numpad),
    key(KeyCode::KEY_KP9, "Numpad9", "9", Numpad),
    key(KeyCode::KEY_KPMINUS, "NumpadSubtract", "-", Numpad),
    key(KeyCode::KEY_KP4, "Numpad4", "4", Numpad),
    key(KeyCode::KEY_KP5, "Numpad5", "5", Numpad),
    key(KeyCode::KEY_KP6, "Numpad6", "6", Numpad),
    key(KeyCode::KEY_KPPLUS, "NumpadAdd", "+", Numpad),
    key(KeyCode::KEY_KP1, "Numpad1", "1", Numpad),
    key(KeyCode::KEY_KP2, "Numpad2", "2", Numpad),
    key(KeyCode::KEY_KP3, "Numpad3", "3", Numpad),
    key(KeyCode::KEY_KP0, "Numpad0", "0", Numpad),
    key(KeyCode::KEY_KPDOT, "NumpadDecimal", ".", Numpad),
    key(KeyCode::KEY_102ND, "IntlBackslash", "<", Punctuation),
    key(KeyCode::KEY_F11, "F11", "F11", Function),
    key(KeyCode::KEY_F12, "F12", "F12", Function),
    key(KeyCode::KEY_KPENTER, "NumpadEnter", "Enter", Numpad),
    key(KeyCode::KEY_RIGHTCTRL, "ControlRight", "Ctrl", Modifier),
    key(KeyCode::KEY_KPSLASH, "NumpadDivide", "/", Numpad),
    key(KeyCode::KEY_SYSRQ, "PrintScreen", "PrtSc", Other),
    key(KeyCode::KEY_RIGHTALT, "AltRight", "Alt", Modifier),
    key(KeyCode::KEY_HOME, "Home", "Home", Navigation),
    key(KeyCode::KEY_UP, "ArrowUp", "↑", Navigation),
    key(KeyCode::KEY_PAGEUP, "PageUp", "PgUp", Navigation),
    key(KeyCode::KEY_LEFT, "ArrowLeft", "←", Navigation),
    key(KeyCode::KEY_RIGHT, "ArrowRight", "→", Navigation),
    key(KeyCode::KEY_END, "End", "End", Navigation),
    key(KeyCode::KEY_DOWN, "ArrowDown", "↓", Navigation),
    key(KeyCode::KEY_PAGEDOWN, "PageDown", "PgDn", Navigation),
    key(KeyCode::KEY_INSERT, "Insert", "Ins", Navigation),
    key(KeyCode::KEY_DELETE, "Delete", "Del", Navigation),
    key(KeyCode::KEY_MUTE, "AudioVolumeMute", "Ses", Other),
    key(KeyCode::KEY_VOLUMEDOWN, "AudioVolumeDown", "Ses-", Other),
    key(KeyCode::KEY_VOLUMEUP, "AudioVolumeUp", "Ses+", Other),
    key(KeyCode::KEY_PAUSE, "Pause", "Pause", Other),
    key(KeyCode::KEY_LEFTMETA, "MetaLeft", "Win", Modifier),
    key(KeyCode::KEY_RIGHTMETA, "MetaRight", "Win", Modifier),
    key(KeyCode::KEY_COMPOSE, "ContextMenu", "Menu", Other),
];

/// Looks up a key by its Linux input event code.
#[must_use]
pub fn key_info(code: u16) -> Option<&'static KeyInfo> {
    KEY_TABLE.iter().find(|info| info.code == code)
}

/// A key press or release captured from a keyboard device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyEvent {
    pub key: &'static KeyInfo,
    pub pressed: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_is_sorted_and_unique() {
        for pair in KEY_TABLE.windows(2) {
            assert!(
                pair[0].code < pair[1].code,
                "{} is out of order",
                pair[1].dom
            );
        }
    }

    #[test]
    fn maps_common_keys_to_mechvibes_names() {
        assert_eq!(key_info(KeyCode::KEY_A.code()).unwrap().dom, "KeyA");
        assert_eq!(key_info(KeyCode::KEY_SPACE.code()).unwrap().dom, "Space");
        assert_eq!(
            key_info(KeyCode::KEY_LEFTSHIFT.code()).unwrap().dom,
            "ShiftLeft"
        );
        assert_eq!(key_info(KeyCode::KEY_1.code()).unwrap().dom, "Digit1");
        assert!(key_info(KeyCode::KEY_BRIGHTNESSUP.code()).is_none());
    }
}
