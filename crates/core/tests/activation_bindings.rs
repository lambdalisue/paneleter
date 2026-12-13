use paneleter_core::{DaemonConfig, Direction, HotkeyFile, Modifier, Request};

#[test]
fn activation_bindings_resolve_before_validation_and_keep_physical_modifiers() {
    let text = "[bindings]\nmod-h='focus left'\nalt-l='focus right'";
    let bindings = HotkeyFile::with_activation(text, Modifier::Super).unwrap();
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
            Modifier::Ctrl
        )
        .is_err()
    );
}

#[test]
fn the_activation_key_defaults_to_alt_and_rejects_shift_and_nonmodifiers() {
    assert_eq!(DaemonConfig::default().activation_key, Modifier::Alt);
    assert_eq!(
        "activation_key='cmd'"
            .parse::<DaemonConfig>()
            .unwrap()
            .activation_key,
        Modifier::Super
    );
    for key in ["shift", "space", "alt-ctrl", ""] {
        assert!(
            format!("activation_key='{key}'")
                .parse::<DaemonConfig>()
                .is_err()
        );
    }
}
