use std::path::PathBuf;

use paneleter_core::Request;

/// What the command line asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    Daemon {
        layouts: Option<PathBuf>,
        hotkeys: Option<PathBuf>,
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
            .parse::<Request>()
            .map_err(|problem| problem.to_string())?;
        Ok(Command::Send(command))
    }
}

fn daemon(mut args: impl Iterator<Item = String>) -> Result<Command, String> {
    let mut layouts = None;
    let mut hotkeys = None;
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
            other => return Err(format!("`daemon` does not take `{other}`")),
        }
    }
    Ok(Command::Daemon { layouts, hotkeys })
}

#[cfg(test)]
mod tests;
