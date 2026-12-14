use super::*;
use std::ffi::OsString;
struct Scratch(PathBuf);
impl Scratch {
    fn new() -> Self {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let path = std::env::temp_dir().join(format!(
            "paneleter-settings-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }
    fn env(&self) -> impl Fn(&str) -> Option<OsString> {
        let root = self.0.clone();
        move |key| {
            (key == "XDG_CONFIG_HOME" || key == "XDG_STATE_HOME")
                .then(|| root.clone().into_os_string())
        }
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn initialization_preserves_existing_files_and_makes_a_usable_configuration() {
    let root = Scratch::new();
    initialize(&DaemonArgs::default(), root.env()).unwrap();
    let path = root.0.join("paneleter/layouts.toml");
    let original = std::fs::read_to_string(&path).unwrap();
    std::fs::write(&path, format!("# customized\n{original}")).unwrap();
    initialize(&DaemonArgs::default(), root.env()).unwrap();
    assert!(
        std::fs::read_to_string(path)
            .unwrap()
            .starts_with("# customized")
    );
    validate(&load(&DaemonArgs::default(), root.env()).unwrap()).unwrap();
}
#[test]
fn an_explicit_missing_config_is_an_error_but_a_missing_default_uses_defaults() {
    let root = Scratch::new();
    assert!(load(&DaemonArgs::default(), root.env()).is_ok());
    let args = DaemonArgs {
        config: Some(root.0.join("missing.toml")),
        ..Default::default()
    };
    assert!(load(&args, root.env()).is_err());
}
#[test]
fn cli_paths_use_the_working_directory_and_file_paths_use_the_config_directory() {
    let root = Scratch::new();
    let path = root.0.join("config.toml");
    std::fs::write(
        &path,
        "layouts='from-file.toml'\nindicators=true\nautosave_seconds=60",
    )
    .unwrap();
    let args = DaemonArgs {
        config: Some(path),
        indicators: Some(false),
        autosave_seconds: Some(0),
        hotkeys: Some("from-cli.toml".into()),
        ..Default::default()
    };
    let loaded = load(&args, root.env()).unwrap();
    assert_eq!(loaded.daemon.layouts, Some(root.0.join("from-file.toml")));
    assert_eq!(loaded.daemon.hotkeys, Some("from-cli.toml".into()));
    assert!(!loaded.daemon.indicators);
    assert_eq!(loaded.daemon.autosave_seconds, 0);
}
#[test]
fn validation_catches_invalid_rules_and_missing_named_snapshots_without_changing_them() {
    let root = Scratch::new();
    initialize(&DaemonArgs::default(), root.env()).unwrap();
    let rules = root.0.join("paneleter/rules.toml");
    std::fs::write(&rules, "invalid=true").unwrap();
    assert!(validate(&load(&DaemonArgs::default(), root.env()).unwrap()).is_err());
    std::fs::write(&rules, "version=1").unwrap();
    let args = DaemonArgs {
        restore: Some("missing".into()),
        ..Default::default()
    };
    assert!(validate(&load(&args, root.env()).unwrap()).is_err());
    assert_eq!(std::fs::read_to_string(rules).unwrap(), "version=1");
}

#[test]
fn missing_optional_hotkeys_are_allowed_but_an_invalid_existing_file_is_rejected() {
    let root = Scratch::new();
    initialize(&DaemonArgs::default(), root.env()).unwrap();
    let path = root.0.join("paneleter/hotkeys.toml");
    std::fs::remove_file(&path).unwrap();
    let loaded = load(&DaemonArgs::default(), root.env()).unwrap();
    assert!(validate(&loaded).is_ok());
    std::fs::write(path, "[bindings]\n'alt-h'='focus nowhere'").unwrap();
    assert!(validate(&loaded).is_err());
}

#[test]
fn builtins_allow_missing_default_files_but_explicit_paths_must_exist() {
    let root = Scratch::new();
    let loaded = load(&DaemonArgs::default(), root.env()).unwrap();
    assert!(validate(&loaded).is_ok());
    for field in ["layouts", "rules"] {
        let config = root.0.join("config.toml");
        std::fs::write(&config, format!("{field}='absent.toml'")).unwrap();
        let options = DaemonArgs {
            config: Some(config),
            ..Default::default()
        };
        assert!(validate(&load(&options, root.env()).unwrap()).is_err());
    }
}

fn running(text: &str) -> DaemonConfig {
    text.parse().unwrap()
}

#[test]
fn a_saved_configuration_that_changes_nothing_running_is_ignored() {
    let current = running("activation_key = \"alt\"\n");
    let next = running("activation_key = \"alt\"\nrestore = \"none\"\n");
    assert_eq!(update(&current, &next, None), Ok(None));
}

#[test]
fn a_changed_activation_key_resolves_the_hotkeys_again() {
    let current = running("activation_key = \"alt\"\n");
    let next = running("activation_key = \"alt-cmd\"\n");
    let changed = update(
        &current,
        &next,
        Some("[bindings]\n\"mod-h\" = \"focus left\"\n"),
    )
    .unwrap()
    .unwrap();
    let hotkeys = changed.hotkeys.unwrap();
    let hotkey = hotkeys.bindings.keys().next().unwrap();
    assert_eq!(hotkey.to_string(), "alt-super-h");
}

#[test]
fn an_activation_key_that_makes_bindings_collide_is_rejected() {
    let current = running("activation_key = \"alt\"\n");
    let next = running("activation_key = \"ctrl\"\n");
    let bindings = "[bindings]\n\"mod-h\" = \"focus left\"\n\"ctrl-mod-h\" = \"move left\"\n";
    assert!(update(&current, &next, Some(bindings)).is_err());
}

#[test]
fn display_settings_change_without_touching_the_hotkeys() {
    let current = running("indicators = true\n");
    let next = running("indicators = false\n");
    let changed = update(&current, &next, Some("[bindings]\n"))
        .unwrap()
        .unwrap();
    assert!(!changed.config.indicators);
    assert!(changed.hotkeys.is_none());
}
