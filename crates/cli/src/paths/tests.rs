use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::PathBuf;

use super::*;

fn env(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<OsString> {
    let vars: BTreeMap<String, OsString> = pairs
        .iter()
        .map(|(k, v)| (k.to_string(), OsString::from(v)))
        .collect();
    move |key| vars.get(key).cloned()
}

#[test]
fn the_layout_file_is_under_xdg_config_home() {
    assert_eq!(
        layout_file(env(&[("XDG_CONFIG_HOME", "/c"), ("HOME", "/h")])),
        Some(PathBuf::from("/c/paneleter/layouts.toml"))
    );
}

#[test]
fn without_xdg_config_home_the_layout_file_is_under_dot_config() {
    assert_eq!(
        layout_file(env(&[("HOME", "/h")])),
        Some(PathBuf::from("/h/.config/paneleter/layouts.toml"))
    );
}

#[test]
fn an_empty_xdg_config_home_counts_as_unset() {
    assert_eq!(
        layout_file(env(&[("XDG_CONFIG_HOME", ""), ("HOME", "/h")])),
        Some(PathBuf::from("/h/.config/paneleter/layouts.toml"))
    );
}

#[test]
fn without_a_home_there_is_no_layout_file() {
    assert_eq!(layout_file(env(&[])), None);
}

#[test]
fn the_socket_is_in_xdg_runtime_dir() {
    assert_eq!(
        socket(env(&[("XDG_RUNTIME_DIR", "/run/user/1"), ("TMPDIR", "/t")])),
        PathBuf::from("/run/user/1/paneleter.sock")
    );
}

#[test]
fn without_xdg_runtime_dir_the_socket_is_in_the_temporary_directory_named_after_the_user() {
    assert_eq!(
        socket(env(&[("TMPDIR", "/t"), ("USER", "me")])),
        PathBuf::from("/t/paneleter-me.sock")
    );
}

#[test]
fn without_tmpdir_the_socket_is_in_slash_tmp() {
    assert_eq!(
        socket(env(&[("USER", "me")])),
        PathBuf::from("/tmp/paneleter-me.sock")
    );
}

#[test]
fn the_hotkey_file_sits_beside_the_layout_file() {
    assert_eq!(
        hotkey_file(env(&[("XDG_CONFIG_HOME", "/c")])),
        Some(PathBuf::from("/c/paneleter/hotkeys.toml"))
    );
    assert_eq!(
        hotkey_file(env(&[("HOME", "/h")])),
        Some(PathBuf::from("/h/.config/paneleter/hotkeys.toml"))
    );
}

#[test]
fn without_a_home_there_is_no_hotkey_file() {
    assert_eq!(hotkey_file(env(&[])), None);
}

#[test]
fn snapshots_use_state_storage_and_rules_use_configuration_storage() {
    assert_eq!(
        snapshot_directory(env(&[("XDG_STATE_HOME", "/state"), ("HOME", "/h")])),
        Some(PathBuf::from("/state/paneleter/snapshots"))
    );
    assert_eq!(
        snapshot_directory(env(&[("HOME", "/h")])),
        Some(PathBuf::from("/h/.local/state/paneleter/snapshots"))
    );
    assert_eq!(
        rules_file(env(&[("XDG_CONFIG_HOME", "/config")])),
        Some(PathBuf::from("/config/paneleter/rules.toml"))
    );
    assert_eq!(snapshot_directory(env(&[])), None);
}
