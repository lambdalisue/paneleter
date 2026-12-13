use crate::control::{Operation, snapshot_name};
use std::path::PathBuf;

/// Optional overrides keep explicit false/zero distinct from an omitted flag.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DaemonArgs {
    pub config: Option<PathBuf>,
    pub layouts: Option<PathBuf>,
    pub hotkeys: Option<PathBuf>,
    pub rules: Option<PathBuf>,
    pub snapshot_dir: Option<PathBuf>,
    pub restore: Option<String>,
    pub apply_rules: Option<bool>,
    pub autosave_seconds: Option<u64>,
    pub indicators: Option<bool>,
    pub background: bool,
}
impl DaemonArgs {
    pub fn apply_to(&self, config: &mut paneleter_core::DaemonConfig) {
        macro_rules! copy {
            ($($field:ident),*) => { $(if let Some(value) = &self.$field { config.$field = Some(value.clone()); })* };
        }
        copy!(layouts, hotkeys, rules, snapshot_dir);
        if let Some(value) = &self.restore {
            config.restore = value.clone();
        }
        if let Some(value) = self.apply_rules {
            config.apply_rules = value;
        }
        if let Some(value) = self.autosave_seconds {
            config.autosave_seconds = value;
        }
        if let Some(value) = self.indicators {
            config.indicators = value;
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfigAction {
    Init,
    Check,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServiceAction {
    Install,
    Uninstall,
    Start,
    Stop,
    Restart,
    Status,
    Logs,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    Daemon(DaemonArgs),
    Config {
        action: ConfigAction,
        options: DaemonArgs,
    },
    Doctor {
        options: DaemonArgs,
        request_permissions: bool,
    },
    Service {
        action: ServiceAction,
        config: Option<PathBuf>,
        follow: bool,
        dry_run: bool,
    },
    Status,
    Send(String),
    Help,
    Version,
}
impl Command {
    pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Self, String> {
        let mut args = args.into_iter();
        let words: Vec<String> = match args.next() {
            None => return Ok(Self::Help),
            Some(first) => match first.as_str() {
                "-h" | "--help" => return Ok(Self::Help),
                "--version" => return Ok(Self::Version),
                "daemon" => return options(args, None).map(Self::Daemon),
                "config" => {
                    let action = match args.next().as_deref() {
                        Some("init") => ConfigAction::Init,
                        Some("check") => ConfigAction::Check,
                        _ => return Err("usage: config <init/check> [--config PATH]".into()),
                    };
                    let options = options(args, None)?;
                    if action == ConfigAction::Init
                        && options
                            != (DaemonArgs {
                                config: options.config.clone(),
                                ..Default::default()
                            })
                    {
                        return Err("config init accepts only --config".into());
                    }
                    return Ok(Self::Config { action, options });
                }
                "doctor" => {
                    let mut request_permissions = false;

                    return Ok(Self::Doctor {
                        options: options(args, Some(&mut request_permissions))?,
                        request_permissions,
                    });
                }
                "service" => return service(args),
                "status" => {
                    if args.next().is_some() {
                        return Err("status takes no arguments".into());
                    }
                    return Ok(Self::Status);
                }
                _ => std::iter::once(first).chain(args).collect(),
            },
        };
        let command = words.join(" ");
        command.parse::<Operation>()?;
        Ok(Self::Send(command))
    }
}
fn options(
    mut args: impl Iterator<Item = String>,
    mut permissions: Option<&mut bool>,
) -> Result<DaemonArgs, String> {
    let mut out = DaemonArgs::default();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--config" => out.config = Some(args.next().ok_or("`--config` needs a path")?.into()),
            "--layouts" => {
                out.layouts = Some(args.next().ok_or("`--layouts` needs a path")?.into())
            }
            "--hotkeys" => {
                out.hotkeys = Some(args.next().ok_or("`--hotkeys` needs a path")?.into())
            }
            "--rules" => out.rules = Some(args.next().ok_or("`--rules` needs a path")?.into()),
            "--snapshot-dir" => {
                out.snapshot_dir = Some(args.next().ok_or("`--snapshot-dir` needs a path")?.into())
            }
            "--restore" => {
                let value = args
                    .next()
                    .ok_or("`--restore` needs latest, none, or a snapshot name")?;
                snapshot_name(&value)?;
                out.restore = Some(value);
            }
            "--apply-rules" => out.apply_rules = Some(true),
            "--no-apply-rules" => out.apply_rules = Some(false),
            "--indicators" => out.indicators = Some(true),
            "--no-indicators" => out.indicators = Some(false),
            "--background" => out.background = true,
            "--request-permissions" => match permissions.as_deref_mut() {
                Some(flag) => *flag = true,
                None => return Err("--request-permissions is available only with doctor".into()),
            },
            "--autosave-seconds" => {
                let value = args
                    .next()
                    .ok_or("`--autosave-seconds` needs a number")?
                    .parse::<u64>()
                    .map_err(|_| "invalid autosave interval")?;
                if value > 86400 {
                    return Err("autosave interval must be between 0 and 86400 seconds".into());
                }
                out.autosave_seconds = Some(value);
            }
            other => return Err(format!("unknown option `{other}`")),
        }
    }
    Ok(out)
}
fn service(mut args: impl Iterator<Item = String>) -> Result<Command, String> {
    let action = match args.next().as_deref() {
        Some("install") => ServiceAction::Install,
        Some("uninstall") => ServiceAction::Uninstall,
        Some("start") => ServiceAction::Start,
        Some("stop") => ServiceAction::Stop,
        Some("restart") => ServiceAction::Restart,
        Some("status") => ServiceAction::Status,
        Some("logs") => ServiceAction::Logs,
        _ => {
            return Err("usage: service <install/uninstall/start/stop/restart/status/logs>".into());
        }
    };
    let mut config = None;
    let mut follow = false;
    let mut dry_run = false;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--config" if action == ServiceAction::Install => {
                config = Some(args.next().ok_or("`--config` needs a path")?.into())
            }
            "--follow" if action == ServiceAction::Logs => follow = true,
            "--dry-run" if action == ServiceAction::Install => dry_run = true,
            other => return Err(format!("service does not take `{other}`")),
        }
    }
    Ok(Command::Service {
        action,
        config,
        follow,
        dry_run,
    })
}
#[cfg(test)]
mod tests;
