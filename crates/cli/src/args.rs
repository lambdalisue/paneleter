use std::path::PathBuf;

use crate::control::{Operation, snapshot_name};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveryOptions {
    pub restore: String,
    pub snapshot_dir: Option<PathBuf>,
    pub rules: Option<PathBuf>,
    pub apply_rules: bool,
    pub autosave_seconds: u64,
}
impl Default for RecoveryOptions {
    fn default() -> Self {
        Self {
            restore: "latest".into(),
            snapshot_dir: None,
            rules: None,
            apply_rules: false,
            autosave_seconds: 2,
        }
    }
}

/// What the command line asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    Daemon {
        layouts: Option<PathBuf>,
        hotkeys: Option<PathBuf>,
        recovery: RecoveryOptions,
    },
    /// A command for the running daemon, checked and normalized.
    Send(String),
    Help,
    Version,
}

impl Command {
    pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Self, String> {
        let mut args = args.into_iter();
        let words: Vec<String> = match args.next() {
            None => return Ok(Command::Help),
            Some(first) => match first.as_str() {
                "-h" | "--help" => return Ok(Command::Help),
                "--version" => return Ok(Command::Version),
                "daemon" => return daemon(args),
                _ => std::iter::once(first).chain(args).collect(),
            },
        };
        let command = words.join(" ");
        command
            .parse::<Operation>()
            .map_err(|problem| problem.to_string())?;
        Ok(Command::Send(command))
    }
}

fn daemon(mut args: impl Iterator<Item = String>) -> Result<Command, String> {
    let mut layouts = None;
    let mut hotkeys = None;
    let mut recovery = RecoveryOptions::default();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--layouts" => {
                let path = args.next().ok_or("`--layouts` needs a path")?;
                layouts = Some(PathBuf::from(path));
            }
            "--hotkeys" => {
                let path = args.next().ok_or("`--hotkeys` needs a path")?;
                hotkeys = Some(PathBuf::from(path));
            }
            "--restore" => {
                let choice = args
                    .next()
                    .ok_or("`--restore` needs latest, none, or a snapshot name")?;
                snapshot_name(&choice)?;
                recovery.restore = choice;
            }
            "--snapshot-dir" => {
                recovery.snapshot_dir =
                    Some(args.next().ok_or("`--snapshot-dir` needs a path")?.into())
            }
            "--rules" => recovery.rules = Some(args.next().ok_or("`--rules` needs a path")?.into()),
            "--apply-rules" => recovery.apply_rules = true,
            "--autosave-seconds" => {
                recovery.autosave_seconds = args
                    .next()
                    .ok_or("`--autosave-seconds` needs a number")?
                    .parse()
                    .map_err(|_| "invalid autosave interval")?;
                if recovery.autosave_seconds > 86400 {
                    return Err("autosave interval must be between 0 and 86400 seconds".into());
                }
            }
            other => return Err(format!("`daemon` does not take `{other}`")),
        }
    }
    Ok(Command::Daemon {
        layouts,
        hotkeys,
        recovery,
    })
}

#[cfg(test)]
mod tests;
