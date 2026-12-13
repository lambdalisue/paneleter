use paneleter_core::{HotkeyFile, LayoutFile};

#[test]
fn daily_use_layouts_match_the_two_displays_in_cycle_order() {
    let file: LayoutFile = include_str!("../../../examples/daily-use/layouts.toml")
        .parse()
        .expect("the daily-use layouts should load");
    assert!(file.warnings.is_empty());
    assert_eq!(
        file.display("DELL U4025QW").unwrap().layouts,
        ["wide-3x2", "wide-3x2-center", "wide-2x2"]
    );
    assert_eq!(
        file.display("DELL S2725QS").unwrap().layouts,
        ["portrait-1x3", "portrait-1x2"]
    );
    assert!(file.display("unconfigured display").is_none());
}

#[test]
fn panel_aliases_follow_the_navigation_key_positions() {
    let file: LayoutFile = include_str!("../../../examples/daily-use/layouts.toml")
        .parse()
        .unwrap();
    for name in ["wide-3x2", "wide-3x2-center"] {
        let layout = &file.layouts[name];
        for (index, alias) in ["insert", "home", "pageup", "delete", "end", "pagedown"]
            .into_iter()
            .enumerate()
        {
            assert_eq!(layout.panel(alias), Some(index));
        }
    }
    let layout = &file.layouts["wide-2x2"];
    for (index, alias) in ["insert", "pageup", "delete", "pagedown"]
        .into_iter()
        .enumerate()
    {
        assert_eq!(layout.panel(alias), Some(index));
    }
    assert_eq!(layout.panel("home"), None);
    assert_eq!(layout.panel("end"), None);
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
    assert_eq!(file.bindings.len(), 36);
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
    for key in ["insert", "home", "pageup", "delete", "end", "pagedown"] {
        assert_eq!(
            file.bindings[&format!("alt-{key}").parse().unwrap()],
            Request::FocusPanel(key.into())
        );
        assert_eq!(
            file.bindings[&format!("ctrl-alt-{key}").parse().unwrap()],
            Request::Place(key.into())
        );
    }
    assert_eq!(
        file.bindings[&"ctrl-alt-space".parse().unwrap()],
        Request::LayoutNext
    );
}

#[test]
fn the_daily_use_rules_start_without_moving_any_windows() {
    let rules: paneleter_core::RulesFile = include_str!("../../../examples/daily-use/rules.toml")
        .parse()
        .unwrap();
    assert!(rules.window_rules.is_empty());
}
