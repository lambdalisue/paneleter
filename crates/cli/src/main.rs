mod args;
mod control;
#[cfg(target_os = "macos")]
mod daemon;
#[cfg(any(test, unix))]
mod paths;
#[cfg(unix)]
mod protocol;
#[cfg(target_os = "macos")]
mod recovery;
#[cfg(any(test, target_os = "macos"))]
mod reload;
#[cfg(any(test, target_os = "macos"))]
mod snapshots;

use std::process::ExitCode;

use args::Command;

const USAGE: &str = "\
usage: paneleter daemon [--layouts PATH] [--hotkeys PATH]
       paneleter snapshot <save/restore> NAME
       paneleter rules apply
       paneleter place <panel>
       paneleter place --center
       paneleter toggle
       paneleter move <direction>
       paneleter swap <direction>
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

A direction is left, right, up or down. Every command but `daemon` acts on
the running daemon.";

fn main() -> ExitCode {
    let command = match Command::parse(std::env::args().skip(1)) {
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
        Command::Daemon {
            layouts,
            hotkeys,
            recovery,
        } => daemon(layouts, hotkeys, recovery),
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
fn daemon(
    layouts: Option<std::path::PathBuf>,
    hotkeys: Option<std::path::PathBuf>,
    recovery: args::RecoveryOptions,
) -> Result<(), String> {
    daemon::run(layouts, hotkeys, recovery)
}

#[cfg(not(target_os = "macos"))]
fn daemon(
    _layouts: Option<std::path::PathBuf>,
    _hotkeys: Option<std::path::PathBuf>,
    _recovery: args::RecoveryOptions,
) -> Result<(), String> {
    Err("the daemon runs only on macOS so far".into())
}

#[cfg(unix)]
fn send(command: &str) -> Result<(), String> {
    protocol::send(&paths::socket(|key| std::env::var_os(key)), command)
}

#[cfg(not(unix))]
fn send(_command: &str) -> Result<(), String> {
    Err("talking to the daemon is not supported on this system yet".into())
}
