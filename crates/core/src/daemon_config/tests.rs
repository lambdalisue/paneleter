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
