use super::*;
#[test]
fn launch_agent_preserves_arguments_and_escapes_xml_without_a_shell() {
    let root = std::env::temp_dir().join("pane & leter");
    let plan = Plan::new(
        root.clone(),
        root.join("Paneleter.app/Contents/MacOS/paneleter"),
        root.join("config <work>.toml"),
        [
            (
                "XDG_STATE_HOME".into(),
                root.join("state").to_string_lossy().into_owned(),
            ),
            ("TOKEN".into(), "secret".into()),
        ]
        .into(),
    )
    .unwrap();
    let xml = plan.xml().unwrap();
    assert!(xml.contains("pane &amp; leter"));
    assert!(xml.contains("config &lt;work&gt;.toml"));
    assert!(xml.contains("<string>--background</string>"));
    assert!(xml.contains("<key>SuccessfulExit</key><false/>"));
    assert!(xml.contains("XDG_STATE_HOME"));
    assert!(!xml.contains("TOKEN"));
    assert!(!xml.contains("secret"));
    assert!(!xml.contains("/bin/sh"));
}
#[test]
fn service_configuration_requires_absolute_persistent_paths() {
    assert!(
        Plan::new(
            "relative".into(),
            "program".into(),
            "config.toml".into(),
            Default::default()
        )
        .is_err()
    );
}
#[test]
fn malformed_xml_values_are_rejected() {
    assert!(xml_text("bad\u{1}value").is_err());
    assert_eq!(xml_text("safe\nvalue").unwrap(), "safe\nvalue");
}

#[test]
fn an_unmanaged_login_definition_is_never_overwritten() {
    let root = std::env::temp_dir().join(format!("paneleter-agent-test-{}", std::process::id()));
    let plan = Plan::new(
        root.clone(),
        root.join("paneleter"),
        root.join("config.toml"),
        Default::default(),
    )
    .unwrap();
    std::fs::create_dir_all(plan.agent.parent().unwrap()).unwrap();
    std::fs::write(&plan.agent, "user's own launch agent").unwrap();
    assert!(write_agent(&plan).is_err());
    assert_eq!(
        std::fs::read_to_string(&plan.agent).unwrap(),
        "user's own launch agent"
    );
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn restart_replaces_a_loaded_job_even_if_shutdown_teardown_is_still_finishing() {
    assert_eq!(
        kickstart_args(ServiceAction::Restart, true, "gui/1/service"),
        ["kickstart", "-k", "gui/1/service"]
    );
    assert_eq!(
        kickstart_args(ServiceAction::Start, true, "gui/1/service"),
        ["kickstart", "gui/1/service"]
    );
    assert_eq!(
        kickstart_args(ServiceAction::Restart, false, "gui/1/service"),
        ["kickstart", "gui/1/service"]
    );
}

struct Scratch(PathBuf);
impl Scratch {
    fn new() -> Self {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let path = std::env::temp_dir().join(format!(
            "paneleter-service-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }
    fn plan(&self, name: &str) -> Plan {
        Plan::new(
            self.0.clone(),
            self.0.join("paneleter"),
            self.0.join(name),
            Default::default(),
        )
        .unwrap()
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn registered_environment_selects_the_saved_socket_and_snapshot_storage() {
    let root = Scratch::new();
    let config = root.0.join("config.toml");
    fs::write(&config, "restore='work'").unwrap();
    let saved = root.0.join("saved-state");
    let runtime = root.0.join("runtime");
    let document = serde_json::json!({
        "Label": LABEL,
        "ProgramArguments": [root.0.join("paneleter"), "daemon", "--config", config, "--background"],
        "EnvironmentVariables": {"HOME": root.0, "USER": "saved-user", "XDG_STATE_HOME": saved, "XDG_RUNTIME_DIR": runtime}
    }).to_string();
    let registered = Registered::from_json(document.as_bytes()).unwrap();
    assert_eq!(registered.socket(), runtime.join("paneleter.sock"));
    let loaded = registered.settings().unwrap();
    assert_eq!(
        loaded.daemon.snapshot_dir,
        Some(saved.join("paneleter/snapshots"))
    );
    assert_eq!(loaded.daemon.restore, "work");
}

#[test]
fn activation_failure_restores_the_previous_definition_and_registration_state() {
    let root = Scratch::new();
    let old = root.plan("old.toml");
    write_agent(&old).unwrap();
    let original = fs::read_to_string(&old.agent).unwrap();
    let new = root.plan("new.toml");
    let mut calls = Vec::new();
    let result = replace_definition(
        &new,
        Some(&original),
        true,
        true,
        || Ok(()),
        |load, enabled| {
            calls.push((load, enabled));
            let actual = fs::read_to_string(&new.agent).unwrap();
            if calls.len() == 1 {
                assert!(actual.contains("new.toml"));
                Err("injected bootstrap failure".into())
            } else {
                assert_eq!(actual, original);
                Ok(())
            }
        },
    );
    assert!(result.unwrap_err().contains("injected bootstrap failure"));
    assert_eq!(fs::read_to_string(&old.agent).unwrap(), original);
    assert_eq!(calls, [(true, true), (true, true)]);
}

#[test]
fn failed_first_registration_removes_the_new_definition_and_keeps_login_disabled() {
    let root = Scratch::new();
    let new = root.plan("new.toml");
    let mut calls = Vec::new();
    let result = replace_definition(
        &new,
        None,
        false,
        false,
        || Ok(()),
        |load, enabled| {
            calls.push((load, enabled));
            if calls.len() == 1 {
                Err("injected bootstrap failure".into())
            } else {
                assert!(!new.agent.exists());
                Ok(())
            }
        },
    );
    assert!(result.is_err());
    assert!(!new.agent.exists());
    assert_eq!(calls, [(true, true), (false, false)]);
}

#[test]
fn login_preference_parsing_preserves_enabled_and_disabled_states() {
    for (value, expected) in [
        ("enabled", true),
        ("false", true),
        ("disabled", false),
        ("true", false),
    ] {
        assert_eq!(
            parse_enabled(&format!(
                "disabled services = {{\n\"{LABEL}\" => {value}\n}}\n"
            ))
            .unwrap(),
            expected
        );
    }
    assert!(parse_enabled("disabled services = {}\n").unwrap());
    assert!(parse_enabled(&format!("\"{LABEL}\" => unknown\n")).is_err());
}

#[test]
fn failed_shutdown_does_not_replace_the_definition_or_touch_launchd() {
    let root = Scratch::new();
    let old = root.plan("old.toml");
    write_agent(&old).unwrap();
    let previous = fs::read_to_string(&old.agent).unwrap();
    let new = root.plan("new.toml");
    let result = replace_definition(
        &new,
        Some(&previous),
        true,
        true,
        || Err("shutdown not acknowledged".into()),
        |_, _| panic!("launchd must remain unchanged"),
    );
    assert!(result.is_err());
    assert_eq!(fs::read_to_string(&old.agent).unwrap(), previous);
}

#[test]
fn a_registration_error_does_not_hide_a_rollback_error() {
    let root = Scratch::new();
    let old = root.plan("old.toml");
    write_agent(&old).unwrap();
    let previous = fs::read_to_string(&old.agent).unwrap();
    let new = root.plan("new.toml");
    let mut call = 0;
    let result = replace_definition(
        &new,
        Some(&previous),
        true,
        false,
        || Ok(()),
        |_, _| {
            call += 1;
            Err(if call == 1 {
                "new registration failed"
            } else {
                "old registration failed"
            }
            .into())
        },
    )
    .unwrap_err();
    assert!(
        result.contains("new registration failed") && result.contains("old registration failed")
    );
    assert_eq!(fs::read_to_string(&old.agent).unwrap(), previous);
}
