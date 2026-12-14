use paneleter_settings::{Held, record, shown};

fn held(ctrl: bool, alt: bool, shift: bool, cmd: bool) -> Held {
    Held {
        ctrl,
        alt,
        shift,
        cmd,
    }
}

#[test]
fn the_activation_key_is_written_as_mod() {
    assert_eq!(
        record("KeyH", held(false, true, false, false), "alt"),
        Ok("mod-h".into())
    );
    assert_eq!(
        record("KeyH", held(true, true, false, false), "alt"),
        Ok("ctrl-mod-h".into())
    );
    assert_eq!(
        record("Digit1", held(false, true, true, false), "alt"),
        Ok("mod-shift-1".into())
    );
    assert_eq!(
        record("ArrowLeft", held(false, true, false, true), "alt-cmd"),
        Ok("mod-left".into())
    );
}

#[test]
fn modifiers_short_of_the_activation_key_are_written_out() {
    assert_eq!(
        record("KeyH", held(false, true, false, false), "alt-cmd"),
        Ok("alt-h".into())
    );
}

#[test]
fn a_shortcut_never_takes_a_key_away_from_typing() {
    assert!(record("KeyH", held(false, false, false, false), "alt").is_err());
    assert!(record("KeyH", held(false, false, true, false), "alt").is_err());
    assert_eq!(
        record("F5", held(false, false, false, false), "alt"),
        Ok("f5".into())
    );
}

#[test]
fn modifiers_alone_and_unknown_keys_are_not_a_shortcut() {
    assert!(record("AltLeft", held(false, true, false, false), "alt").is_err());
    assert!(record("NumpadAdd", held(false, true, false, false), "alt").is_err());
}

#[test]
fn shortcuts_are_shown_with_mac_symbols() {
    assert_eq!(shown("ctrl-mod-h"), (true, "⌃H".into()));
    assert_eq!(shown("mod-shift-pageup"), (true, "⇧Page Up".into()));
    assert_eq!(shown("alt-cmd-return"), (false, "⌥⌘↩".into()));
}
