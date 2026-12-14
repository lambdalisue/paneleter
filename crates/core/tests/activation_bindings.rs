use paneleter_core::{ActivationKey, DaemonConfig, Direction, HotkeyFile, Modifier, Request};

fn key(text: &str) -> ActivationKey {
    text.parse().unwrap()
}

#[test]
fn activation_bindings_resolve_before_validation_and_keep_physical_modifiers() {
    let text = "[bindings]\nmod-h='focus left'\nalt-l='focus right'";
    let bindings = HotkeyFile::with_activation(text, &key("super")).unwrap();
    assert_eq!(
        bindings.bindings[&"super-h".parse().unwrap()],
        Request::Focus(Direction::Left)
    );
    assert_eq!(
        bindings.bindings[&"alt-l".parse().unwrap()],
        Request::Focus(Direction::Right)
    );
    assert!(
        HotkeyFile::with_activation(
            "[bindings]\nmod-h='focus left'\nctrl-mod-h='move left'",
            &key("ctrl")
        )
        .is_err()
    );
}

#[test]
fn a_combined_activation_key_resolves_mod_to_every_modifier_in_it() {
    let text = "[bindings]\nmod-h='focus left'\nshift-mod-h='move left'";
    let bindings = HotkeyFile::with_activation(text, &key("alt-super")).unwrap();
    assert_eq!(
        bindings.bindings[&"alt-super-h".parse().unwrap()],
        Request::Focus(Direction::Left)
    );
    assert_eq!(
        bindings.bindings[&"shift-alt-super-h".parse().unwrap()],
        Request::Move(Direction::Left)
    );
}

#[test]
fn the_activation_key_defaults_to_alt_and_accepts_combinations() {
    assert_eq!(DaemonConfig::default().activation_key, key("alt"));
    let config = |text: &str| format!("activation_key='{text}'").parse::<DaemonConfig>();
    assert_eq!(
        config("cmd").unwrap().activation_key.modifiers(),
        [Modifier::Super]
    );
    assert_eq!(
        config("alt-cmd").unwrap().activation_key.modifiers(),
        [Modifier::Alt, Modifier::Super]
    );
    assert_eq!(
        config("shift-ctrl").unwrap().activation_key.modifiers(),
        [Modifier::Ctrl, Modifier::Shift]
    );
}

#[test]
fn the_activation_key_rejects_shift_alone_repeats_and_nonmodifiers() {
    for text in ["shift", "space", "alt-alt", "alt-h", "", "alt-"] {
        assert!(
            format!("activation_key='{text}'")
                .parse::<DaemonConfig>()
                .is_err(),
            "{text} should be rejected"
        );
    }
}
