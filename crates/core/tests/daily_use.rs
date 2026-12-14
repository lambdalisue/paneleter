use paneleter_core::{HotkeyFile, LayoutFile};

#[test]
fn daily_use_settings_use_the_standard_catalog_without_hardware_matching() {
    let file: LayoutFile = include_str!("../../../examples/daily-use/layouts.toml")
        .parse()
        .unwrap();
    assert_eq!(file.layouts.len(), 6);
    assert!(file.displays.is_empty());
}

#[test]
fn daily_use_hotkeys_load() {
    let _: HotkeyFile = include_str!("../../../examples/daily-use/hotkeys.toml")
        .parse()
        .expect("the daily-use hotkeys should load");
}

#[test]
fn daily_use_binds_every_requested_navigation_command() {
    use paneleter_core::{Direction, Request, StackDirection};

    let file: HotkeyFile = include_str!("../../../examples/daily-use/hotkeys.toml")
        .parse()
        .unwrap();
    assert_eq!(file.bindings.len(), 60);
    assert_eq!(
        file.bindings[&"ctrl-alt-return".parse().unwrap()],
        Request::TogglePlacement
    );
    for (key, direction) in [("n", StackDirection::Next), ("p", StackDirection::Previous)] {
        assert_eq!(
            file.bindings[&format!("alt-{key}").parse().unwrap()],
            Request::FocusStack(direction)
        );
    }
    for (key, direction) in [
        ("h", Direction::Left),
        ("j", Direction::Down),
        ("k", Direction::Up),
        ("l", Direction::Right),
    ] {
        assert_eq!(
            file.bindings[&format!("alt-{key}").parse().unwrap()],
            Request::Focus(direction)
        );
        assert_eq!(
            file.bindings[&format!("ctrl-alt-{key}").parse().unwrap()],
            Request::Move(direction)
        );
        assert_eq!(
            file.bindings[&format!("alt-shift-{key}").parse().unwrap()],
            Request::Swap(direction)
        );
    }
    for (key, direction) in [
        ("left", Direction::Left),
        ("down", Direction::Down),
        ("up", Direction::Up),
        ("right", Direction::Right),
    ] {
        assert_eq!(
            file.bindings[&format!("alt-{key}").parse().unwrap()],
            Request::FocusDisplay(direction)
        );
        assert_eq!(
            file.bindings[&format!("ctrl-alt-{key}").parse().unwrap()],
            Request::MoveDisplay(direction)
        );
    }
    for number in 1..=6 {
        assert_eq!(
            file.bindings[&format!("alt-{number}").parse().unwrap()],
            Request::FocusPanel(number.to_string())
        );
        assert_eq!(
            file.bindings[&format!("ctrl-alt-{number}").parse().unwrap()],
            Request::Place(number.to_string())
        );
        assert_eq!(
            file.bindings[&format!("alt-shift-{number}").parse().unwrap()],
            Request::SwapPanel(number.to_string())
        );
    }
    for key in ["insert", "home", "pageup", "delete", "end", "pagedown"] {
        assert_eq!(
            file.bindings[&format!("alt-{key}").parse().unwrap()],
            Request::FocusPanel(key.to_owned())
        );
        assert_eq!(
            file.bindings[&format!("ctrl-alt-{key}").parse().unwrap()],
            Request::Place(key.to_owned())
        );
        assert_eq!(
            file.bindings[&format!("alt-shift-{key}").parse().unwrap()],
            Request::SwapPanel(key.to_owned())
        );
    }
    assert_eq!(
        file.bindings[&"ctrl-alt-space".parse().unwrap()],
        Request::LayoutNext
    );
}

#[test]
fn the_daily_use_rules_separate_display_policy_from_explicit_window_actions() {
    let rules: paneleter_core::RulesFile = include_str!("../../../examples/daily-use/rules.toml")
        .parse()
        .unwrap();
    assert_eq!(
        rules.display_rules[0].layouts.as_deref(),
        Some(["wide".to_owned(), "wide-center".to_owned()].as_slice())
    );
    assert_eq!(rules.window_rules.len(), 1);
    assert!(rules.display_rules[0].layout.is_none());
}
