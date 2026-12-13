use super::*;
fn parse(args: &[&str]) -> Result<Command, String> {
    Command::parse(args.iter().map(|arg| arg.to_string()))
}
#[test]
fn daemon_keeps_omitted_options_distinct_from_explicit_overrides() {
    assert_eq!(
        parse(&["daemon"]),
        Ok(Command::Daemon(DaemonArgs::default()))
    );
    let Command::Daemon(options) = parse(&[
        "daemon",
        "--no-indicators",
        "--autosave-seconds",
        "0",
        "--no-apply-rules",
    ])
    .unwrap() else {
        panic!("daemon")
    };
    let mut config: paneleter_core::DaemonConfig =
        "indicators=true\nautosave_seconds=60\napply_rules=true"
            .parse()
            .unwrap();
    options.apply_to(&mut config);
    assert!(!config.indicators);
    assert_eq!(config.autosave_seconds, 0);
    assert!(!config.apply_rules);
}
#[test]
fn daemon_accepts_file_and_recovery_options() {
    let Command::Daemon(options) = parse(&[
        "daemon",
        "--config",
        "config.toml",
        "--layouts",
        "layout.toml",
        "--hotkeys",
        "keys.toml",
        "--restore",
        "work",
    ])
    .unwrap() else {
        panic!("daemon")
    };
    assert_eq!(options.config, Some("config.toml".into()));
    assert_eq!(options.layouts, Some("layout.toml".into()));
    assert_eq!(options.hotkeys, Some("keys.toml".into()));
    assert_eq!(options.restore.as_deref(), Some("work"));
}
#[test]
fn missing_values_and_invalid_daemon_options_are_errors() {
    for args in [
        vec!["daemon", "--layouts"],
        vec!["daemon", "--config"],
        vec!["daemon", "--hotkeys"],
        vec!["daemon", "--restore", "../work"],
        vec!["daemon", "--autosave-seconds", "-1"],
        vec!["daemon", "--autosave-seconds", "86401"],
        vec!["daemon", "--verbose"],
    ] {
        assert!(parse(&args).is_err(), "{args:?}");
    }
}
#[test]
fn configuration_and_service_commands_do_not_go_to_the_daemon_socket() {
    assert!(matches!(
        parse(&["config", "init"]).unwrap(),
        Command::Config {
            action: ConfigAction::Init,
            ..
        }
    ));
    assert!(matches!(
        parse(&["config", "check", "--config", "a.toml"]).unwrap(),
        Command::Config {
            action: ConfigAction::Check,
            ..
        }
    ));
    assert!(matches!(
        parse(&["doctor", "--request-permissions"]).unwrap(),
        Command::Doctor {
            request_permissions: true,
            ..
        }
    ));
    assert!(matches!(
        parse(&["service", "install", "--config", "a.toml"]).unwrap(),
        Command::Service {
            action: ServiceAction::Install,
            ..
        }
    ));
    assert!(matches!(
        parse(&["service", "logs", "--follow"]).unwrap(),
        Command::Service { follow: true, .. }
    ));
    assert!(parse(&["service", "stop", "--follow"]).is_err());
    assert_eq!(parse(&["status"]), Ok(Command::Status));
}
#[test]
fn window_commands_are_validated_before_sending() {
    assert_eq!(
        parse(&["move", "display", "left"]),
        Ok(Command::Send("move display left".into()))
    );
    assert!(parse(&["focus", "north"]).is_err());
}
#[test]
fn help_and_version() {
    assert_eq!(parse(&[]), Ok(Command::Help));
    assert_eq!(parse(&["--help"]), Ok(Command::Help));
    assert_eq!(parse(&["-h"]), Ok(Command::Help));
    assert_eq!(parse(&["--version"]), Ok(Command::Version));
}

#[test]
fn a_login_definition_can_be_reviewed_without_installing_it() {
    assert!(matches!(
        parse(&["service", "install", "--dry-run"]).unwrap(),
        Command::Service { dry_run: true, .. }
    ));
    assert!(parse(&["service", "stop", "--dry-run"]).is_err());
}

#[test]
fn doctor_does_not_reinterpret_a_path_as_a_permission_request() {
    let Command::Doctor {
        options,
        request_permissions,
    } = parse(&["doctor", "--config", "--request-permissions"]).unwrap()
    else {
        panic!("doctor")
    };
    assert!(!request_permissions);
    assert_eq!(options.config, Some("--request-permissions".into()));
    assert!(parse(&["daemon", "--request-permissions"]).is_err());
    assert!(parse(&["config", "init", "--no-indicators"]).is_err());
}
