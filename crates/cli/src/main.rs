mod args;
mod control;
#[cfg(target_os = "macos")]
mod daemon;
#[cfg(target_os = "macos")]
mod host;
mod legacy_agent;
mod paths;
#[cfg(unix)]
mod protocol;
#[cfg(target_os = "macos")]
mod recovery;
#[cfg(any(test, target_os = "macos"))]
mod reload;
mod settings;
#[cfg(any(test, target_os = "macos"))]
mod snapshots;

use std::process::ExitCode;

use args::Command;

const USAGE: &str = "\
usage: paneleter daemon [--config PATH] [--layouts PATH] [--hotkeys PATH]
       paneleter config <init/check> [--config PATH]
       paneleter doctor [--config PATH] [--request-permissions]
       paneleter status
       paneleter settings
       paneleter quit
       paneleter snapshot <save/restore> NAME
       paneleter rules apply
       paneleter place <panel>
       paneleter place --center
       paneleter toggle
       paneleter move <direction>
       paneleter swap <direction>
       paneleter swap panel <panel>
       paneleter move display <direction>
       paneleter focus stack <next/previous>
       paneleter focus panel <panel>
       paneleter focus <direction>
       paneleter focus display <direction>
       paneleter layout use <name>
       paneleter layout next

Daemon recovery: --restore latest|none|NAME (default: latest)
                 --snapshot-dir PATH --rules PATH --apply-rules
                 --autosave-seconds N (default: 2; 0 disables)
                 --indicators / --no-indicators (default: enabled)
                 --background (do not prompt for Accessibility permission)

A direction is left, right, up or down. Window commands, status and quit
act on the running daemon; configuration commands work locally.";

fn main() -> ExitCode {
    let arguments: Vec<_> = std::env::args().skip(1).collect();
    // Launch Services supplies this only when the app itself is opened.
    if arguments.is_empty() && std::env::var_os("PANELETER_APP_LAUNCH").is_some() {
        return match open_app() {
            Ok(()) => ExitCode::SUCCESS,
            Err(problem) => fail(&problem),
        };
    }
    let command = match Command::parse(arguments) {
        Ok(command) => command,
        Err(problem) => return fail(&problem),
    };
    let result = match command {
        Command::Help => {
            println!("{USAGE}");
            Ok(())
        }
        Command::Version => {
            println!("paneleter {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        Command::Daemon(options) => daemon(options, None),
        Command::Config { action, options } => match action {
            args::ConfigAction::Init => settings::initialize(&options, |key| std::env::var_os(key)),
            args::ConfigAction::Check => settings::load(&options, |key| std::env::var_os(key))
                .and_then(|loaded| {
                    for warning in settings::validate(&loaded)? {
                        eprintln!("warning: {warning}");
                    }
                    println!("configuration is valid");
                    Ok(())
                }),
        },
        Command::Doctor {
            options,
            request_permissions,
        } => doctor(options, request_permissions),
        Command::Status => send("ping").map(|()| println!("daemon is responding")),
        Command::Send(command) => send(&command),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(problem) => fail(&problem),
    }
}

fn fail(problem: &str) -> ExitCode {
    eprintln!("paneleter: {problem}");
    ExitCode::FAILURE
}

#[cfg(target_os = "macos")]
fn daemon(options: args::DaemonArgs, log: Option<std::fs::File>) -> Result<(), String> {
    daemon::run(options, log)
}
#[cfg(not(target_os = "macos"))]
fn daemon(_options: args::DaemonArgs, _log: Option<std::fs::File>) -> Result<(), String> {
    Err("the daemon runs only on macOS so far".into())
}

/// Runs what opening `Paneleter.app` means: the settings window of the
/// Paneleter already running, or a new one that logs to the user's logs.
fn open_app() -> Result<(), String> {
    if send("ping").is_ok() {
        return send("settings");
    }
    retire_legacy_agent();
    let home = std::env::var_os("HOME").ok_or("HOME is not set")?;
    let directory = std::path::Path::new(&home).join("Library/Logs/Paneleter");
    std::fs::create_dir_all(&directory)
        .map_err(|error| format!("{}: {error}", directory.display()))?;
    let path = directory.join("paneleter.log");
    let log = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .map_err(|error| format!("{}: {error}", path.display()))?;
    daemon(args::DaemonArgs::default(), Some(log))
}

#[cfg(target_os = "macos")]
fn retire_legacy_agent() {
    match legacy_agent::retire() {
        Ok(true) => {
            if let Err(problem) = paneleter_macos::set_opens_at_login(true) {
                eprintln!(
                    "paneleter: could not open at login in place of the old launch agent: {problem}"
                );
            }
        }
        Ok(false) => {}
        Err(problem) => eprintln!("paneleter: could not remove the old launch agent: {problem}"),
    }
}
#[cfg(not(target_os = "macos"))]
fn retire_legacy_agent() {}

fn doctor(options: args::DaemonArgs, request_permissions: bool) -> Result<(), String> {
    let loaded = settings::load(&options, |key| std::env::var_os(key))?;
    for warning in settings::validate(&loaded)? {
        eprintln!("warning: {warning}");
    }
    println!("configuration: valid");
    if let Some(path) = loaded.config_path {
        println!("config: {}", path.display());
    }
    if let Some(path) = loaded.daemon.layouts {
        println!("layouts: {}", path.display());
    }
    if let Some(path) = loaded.daemon.hotkeys {
        println!("hotkeys: {}", path.display());
    }
    if let Some(path) = loaded.daemon.snapshot_dir {
        println!("snapshots: {}", path.display());
    }
    println!("indicators: {}", loaded.daemon.indicators);
    println!(
        "daemon: {}",
        if send("ping").is_ok() {
            "responding"
        } else {
            "not responding"
        }
    );
    permission_check(request_permissions)
}
#[cfg(target_os = "macos")]
fn permission_check(prompt: bool) -> Result<(), String> {
    if paneleter_macos::is_trusted(prompt) {
        println!("accessibility: granted");
        Ok(())
    } else {
        Err("Accessibility permission is missing; allow Paneleter in System Settings > Privacy & Security > Accessibility".into())
    }
}
#[cfg(not(target_os = "macos"))]
fn permission_check(_prompt: bool) -> Result<(), String> {
    Err("window management is available only on macOS".into())
}

#[cfg(unix)]
fn send(command: &str) -> Result<(), String> {
    protocol::send(&paths::socket(|key| std::env::var_os(key)), command)
}

#[cfg(not(unix))]
fn send(_command: &str) -> Result<(), String> {
    Err("talking to the daemon is not supported on this system yet".into())
}
