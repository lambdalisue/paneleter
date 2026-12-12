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
