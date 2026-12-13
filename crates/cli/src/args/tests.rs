use std::path::PathBuf;

use super::*;

fn parse(args: &[&str]) -> Result<Command, String> {
    Command::parse(args.iter().map(|arg| arg.to_string()))
}

#[test]
fn daemon_starts_the_daemon_with_the_default_files() {
    assert_eq!(
        parse(&["daemon"]),
        Ok(Command::Daemon {
            layouts: None,
            hotkeys: None,
            recovery: RecoveryOptions::default()
        })
    );
}

#[test]
fn daemon_takes_another_layout_file() {
    assert_eq!(
        parse(&["daemon", "--layouts", "/tmp/l.toml"]),
        Ok(Command::Daemon {
            layouts: Some(PathBuf::from("/tmp/l.toml")),
            hotkeys: None,
            recovery: RecoveryOptions::default(),
        })
    );
}

#[test]
fn layouts_needs_a_path() {
    assert_eq!(
        parse(&["daemon", "--layouts"]),
        Err("`--layouts` needs a path".into())
    );
}

#[test]
fn an_unknown_daemon_option_is_an_error() {
    assert_eq!(
        parse(&["daemon", "--verbose"]),
        Err("`daemon` does not take `--verbose`".into())
    );
}

#[test]
fn any_other_words_are_a_command_for_the_daemon() {
    assert_eq!(
        parse(&["move", "display", "left"]),
        Ok(Command::Send("move display left".into()))
    );
}

#[test]
fn a_command_is_checked_before_it_is_sent() {
    assert_eq!(
        parse(&["focus", "north"]),
        Err("runs `focus north`, which names an unknown direction `north`".into())
    );
}

#[test]
fn help_and_version() {
    assert_eq!(parse(&[]), Ok(Command::Help));
    assert_eq!(parse(&["--help"]), Ok(Command::Help));
    assert_eq!(parse(&["-h"]), Ok(Command::Help));
    assert_eq!(parse(&["--version"]), Ok(Command::Version));
}

#[test]
fn daemon_takes_another_hotkey_file() {
    assert_eq!(
        parse(&["daemon", "--hotkeys", "/tmp/h.toml"]),
        Ok(Command::Daemon {
            layouts: None,
            hotkeys: Some(PathBuf::from("/tmp/h.toml")),
            recovery: RecoveryOptions::default(),
        })
    );
}

#[test]
fn hotkeys_needs_a_path() {
    assert_eq!(
        parse(&["daemon", "--hotkeys"]),
        Err("`--hotkeys` needs a path".into())
    );
}

#[test]
fn startup_restore_is_latest_by_default_and_can_be_disabled_or_named() {
    for choice in ["latest", "none", "work"] {
        let Command::Daemon { recovery, .. } = parse(&["daemon", "--restore", choice]).unwrap()
        else {
            panic!("daemon")
        };
        assert_eq!(recovery.restore, choice);
    }
    assert!(parse(&["daemon", "--restore", "../work"]).is_err());
    assert!(parse(&["daemon", "--autosave-seconds", "-1"]).is_err());
}
