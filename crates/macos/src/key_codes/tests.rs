use paneleter_core::Hotkey;

use super::*;

fn hotkey(text: &str) -> Hotkey {
    text.parse().expect("the hotkey should parse")
}

/// A US keyboard, in part; the keypad types digits too.
fn us(code: u16, shifted: bool) -> Option<char> {
    match (code, shifted) {
        (0x00, false) => Some('a'),
        (0x12, false) => Some('1'),
        (0x12, true) => Some('!'),
        (0x0C, false) => Some('q'),
        (0x53, _) => Some('1'),
        _ => None,
    }
}

/// A French keyboard, in part: the key at the place of `q` types `a`, and
/// the digit row types digits only with shift.
fn french(code: u16, shifted: bool) -> Option<char> {
    match (code, shifted) {
        (0x0C, false) => Some('a'),
        (0x00, false) => Some('q'),
        (0x12, false) => Some('&'),
        (0x12, true) => Some('1'),
        (0x53, _) => Some('1'),
        _ => None,
    }
}

#[test]
fn a_letter_is_the_key_that_types_it() {
    assert_eq!(key_code(hotkey("cmd-a").key, us), Some(0x00));
}

#[test]
fn a_letter_follows_the_keyboard_layout() {
    assert_eq!(key_code(hotkey("cmd-a").key, french), Some(0x0C));
}

#[test]
fn a_digit_is_the_key_that_types_it() {
    assert_eq!(key_code(hotkey("cmd-1").key, us), Some(0x12));
}

#[test]
fn a_digit_typed_with_shift_is_the_key_of_the_digit_row() {
    assert_eq!(key_code(hotkey("cmd-1").key, french), Some(0x12));
}

#[test]
fn a_key_typing_the_character_unshifted_comes_first() {
    let both = |code, shifted| match (code, shifted) {
        (0x01, true) => Some('a'),
        (0x02, false) => Some('a'),
        _ => None,
    };
    assert_eq!(key_code(hotkey("cmd-a").key, both), Some(0x02));
}

#[test]
fn the_keypad_is_never_the_key() {
    let keypad_only = |code, _| (code == 0x53).then_some('1');
    assert_eq!(key_code(hotkey("cmd-1").key, keypad_only), None);
}

#[test]
fn a_character_no_key_types_has_no_code() {
    assert_eq!(key_code(hotkey("cmd-z").key, us), None);
}

#[test]
fn named_keys_have_fixed_codes() {
    let none = |_, _| None;
    assert_eq!(key_code(hotkey("alt-left").key, none), Some(0x7B));
    assert_eq!(key_code(hotkey("alt-right").key, none), Some(0x7C));
    assert_eq!(key_code(hotkey("alt-down").key, none), Some(0x7D));
    assert_eq!(key_code(hotkey("alt-up").key, none), Some(0x7E));
    assert_eq!(key_code(hotkey("alt-space").key, none), Some(0x31));
    assert_eq!(key_code(hotkey("alt-return").key, none), Some(0x24));
    assert_eq!(key_code(hotkey("alt-escape").key, none), Some(0x35));
    assert_eq!(key_code(hotkey("alt-backspace").key, none), Some(0x33));
    assert_eq!(key_code(hotkey("alt-delete").key, none), Some(0x75));
}

#[test]
fn function_keys_have_fixed_codes() {
    let none = |_, _| None;
    assert_eq!(key_code(hotkey("f1").key, none), Some(0x7A));
    assert_eq!(key_code(hotkey("f12").key, none), Some(0x6F));
    assert_eq!(key_code(hotkey("f20").key, none), Some(0x5A));
}

#[test]
fn modifiers_become_the_systems_flags() {
    assert_eq!(modifier_flags(&hotkey("cmd-a").modifiers), 0x0100);
    assert_eq!(modifier_flags(&hotkey("shift-f1").modifiers), 0x0200);
    assert_eq!(modifier_flags(&hotkey("alt-a").modifiers), 0x0800);
    assert_eq!(modifier_flags(&hotkey("ctrl-a").modifiers), 0x1000);
    assert_eq!(
        modifier_flags(&hotkey("ctrl-alt-shift-cmd-a").modifiers),
        0x1B00
    );
}

#[test]
fn insert_uses_the_mac_help_key_code() {
    assert_eq!(key_code(hotkey("alt-insert").key, |_, _| None), Some(0x72));
}
