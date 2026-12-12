//! Which key of the keyboard a hotkey names, as macOS numbers keys and
//! modifiers.

use std::collections::BTreeSet;

use paneleter_core::{Key, Modifier};

/// The virtual key code of `key`. A letter or digit is the key that types it,
/// asked of `typed` for each code without and then with shift, so it follows
/// the keyboard layout: some layouts type digits only with shift.
pub fn key_code(key: Key, typed: impl Fn(u16, bool) -> Option<char>) -> Option<u16> {
    match key {
        Key::Char(c) => [false, true].into_iter().find_map(|shifted| {
            (0..=MAX_CODE)
                .filter(|code| !KEYPAD.contains(code))
                .find(|&code| typed(code, shifted) == Some(c))
        }),
        Key::F(n) => FUNCTION_KEYS.get(usize::from(n).checked_sub(1)?).copied(),
        Key::Left => Some(0x7B),
        Key::Right => Some(0x7C),
        Key::Down => Some(0x7D),
        Key::Up => Some(0x7E),
        Key::Space => Some(0x31),
        Key::Tab => Some(0x30),
        Key::Return => Some(0x24),
        Key::Escape => Some(0x35),
        Key::Backspace => Some(0x33),
        Key::Insert => Some(0x72),
        Key::Delete => Some(0x75),
        Key::Home => Some(0x73),
        Key::End => Some(0x77),
        Key::PageUp => Some(0x74),
        Key::PageDown => Some(0x79),
    }
}

/// The highest virtual key code a keyboard reports.
const MAX_CODE: u16 = 0x7F;

/// The keypad, which types digits too but is never what a hotkey names.
const KEYPAD: [u16; 18] = [
    0x41, 0x43, 0x45, 0x47, 0x4B, 0x4C, 0x4E, 0x51, 0x52, 0x53, 0x54, 0x55, 0x56, 0x57, 0x58, 0x59,
    0x5B, 0x5C,
];

/// The codes of F1 to F20, which follow no order of their own.
const FUNCTION_KEYS: [u16; 20] = [
    0x7A, 0x78, 0x63, 0x76, 0x60, 0x61, 0x62, 0x64, 0x65, 0x6D, 0x67, 0x6F, 0x69, 0x6B, 0x71, 0x6A,
    0x40, 0x4F, 0x50, 0x5A,
];

/// The modifier flags the system matches a hotkey with.
pub fn modifier_flags(modifiers: &BTreeSet<Modifier>) -> u32 {
    modifiers
        .iter()
        .map(|modifier| match modifier {
            Modifier::Super => 0x0100,
            Modifier::Shift => 0x0200,
            Modifier::Alt => 0x0800,
            Modifier::Ctrl => 0x1000,
        })
        .sum()
}

#[cfg(test)]
mod tests;
