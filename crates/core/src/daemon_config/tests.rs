use super::*;

#[test]
fn defaults_restore_latest_and_show_placement_indicators() {
    let config: DaemonConfig = "".parse().unwrap();
    assert_eq!(config.restore, "latest");
    assert_eq!(config.autosave_seconds, 2);
    assert!(config.indicators);
    assert!(!config.apply_rules);
}

#[test]
fn persisted_options_can_disable_indicators_and_periodic_saving() {
    let config: DaemonConfig =
        "indicators=false\nautosave_seconds=0\nrestore='work'\napply_rules=true"
            .parse()
            .unwrap();
    assert!(!config.indicators);
    assert_eq!(config.autosave_seconds, 0);
    assert_eq!(config.restore, "work");
    assert!(config.apply_rules);
}

#[test]
fn invalid_settings_are_reported_before_the_daemon_runs() {
    for text in [
        "indicator=true",
        "autosave_seconds=86401",
        "autosave_seconds=-1",
        "restore='../work'",
        "indicators='yes'",
    ] {
        assert!(text.parse::<DaemonConfig>().is_err(), "{text}");
    }
}

#[test]
fn file_paths_are_relative_to_the_configuration_file() {
    let mut config: DaemonConfig =
        "layouts='layout.toml'\nhotkeys='keys.toml'\nrules='rules.toml'\nsnapshot_dir='saved'"
            .parse()
            .unwrap();
    let root = std::path::Path::new("settings");
    config.resolve_paths(root);
    assert_eq!(config.layouts, Some(root.join("layout.toml")));
    assert_eq!(config.hotkeys, Some(root.join("keys.toml")));
    assert_eq!(config.rules, Some(root.join("rules.toml")));
    assert_eq!(config.snapshot_dir, Some(root.join("saved")));
}

#[test]
fn border_settings_customize_each_focus_state_and_preserve_omitted_defaults() {
    let config: DaemonConfig = r##"
[borders]
focused_color="#12345680"
unfocused_width=2.5
contrast_width=0.5
offset=3.0
corner_radius=12.0
opacity=0.75
"##
    .parse()
    .unwrap();
    assert_eq!(
        config.borders.focused_color.components(),
        [0x12, 0x34, 0x56, 0x80]
    );
    assert_eq!(config.borders.focused_width, 6.0);
    assert_eq!(config.borders.unfocused_width, 2.5);
    assert_eq!(config.borders.offset, 3.0);
    assert_eq!(config.borders.corner_radius.resolve(9.0), 12.0);
}

#[test]
fn invalid_border_settings_are_rejected_before_native_drawing() {
    for field in [
        "focused_width=-1",
        "unfocused_width=65",
        "opacity=1.1",
        "contrast_width=17",
        "offset=-1",
        "focused_width=nan",
        "opacity=inf",
        "corner_radius='square'",
        "corner_radius=-1",
        "focused_color='blue'",
        "focused_color='#xyzxyz'",
        "unknown=1",
    ] {
        assert!(
            format!("[borders]\n{field}")
                .parse::<DaemonConfig>()
                .is_err(),
            "{field}"
        );
    }
    let defaults = DaemonConfig::default();
    assert_eq!(defaults.borders.corner_radius.resolve(16.), 16.);
}

#[test]
fn the_entire_border_feature_can_be_disabled_without_disabling_other_indicators() {
    let config: DaemonConfig = "[borders]\nenabled=false".parse().unwrap();
    assert!(!config.borders.enabled);
    assert!(config.indicators);
    assert!(DaemonConfig::default().borders.enabled);
}

#[test]
fn overlay_settings_customize_each_part_and_preserve_omitted_defaults() {
    let config: DaemonConfig = r##"
[overlay]
panel_fill="#11223344"
focused_border="#55667788"
"##
    .parse()
    .unwrap();
    let defaults = crate::OverlayConfig::default();
    assert_eq!(
        config.overlay.panel_fill.components(),
        [0x11, 0x22, 0x33, 0x44]
    );
    assert_eq!(
        config.overlay.focused_border.components(),
        [0x55, 0x66, 0x77, 0x88]
    );
    assert_eq!(config.overlay.focused_fill, defaults.focused_fill);
    assert_eq!(config.overlay.card, defaults.card);
}

#[test]
fn invalid_overlay_settings_are_rejected() {
    for field in ["panel_fill='blue'", "card='#12345'", "unknown='#000000'"] {
        assert!(
            format!("[overlay]\n{field}")
                .parse::<DaemonConfig>()
                .is_err(),
            "{field}"
        );
    }
}
