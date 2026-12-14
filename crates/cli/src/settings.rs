use crate::{args::DaemonArgs, paths};
use paneleter_core::{DaemonConfig, HotkeyFile, LayoutFile, RulesFile, Snapshot};
use std::ffi::OsString;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

pub struct Loaded {
    pub config_path: Option<PathBuf>,
    pub daemon: DaemonConfig,
    pub layouts_explicit: bool,
    pub rules_explicit: bool,
}

pub fn load(
    options: &DaemonArgs,
    env: impl Fn(&str) -> Option<OsString>,
) -> Result<Loaded, String> {
    let config_path = options.config.clone().or_else(|| paths::config_file(&env));
    let mut daemon = match &config_path {
        Some(path) => match fs::read_to_string(path) {
            Ok(text) => text
                .parse::<DaemonConfig>()
                .map_err(|error| format!("{}: {error}", path.display()))?,
            Err(error)
                if error.kind() == std::io::ErrorKind::NotFound && options.config.is_none() =>
            {
                DaemonConfig::default()
            }
            Err(error) => return Err(format!("{}: {error}", path.display())),
        },
        None => DaemonConfig::default(),
    };
    let layouts_explicit = daemon.layouts.is_some() || options.layouts.is_some();
    let rules_explicit = daemon.rules.is_some() || options.rules.is_some();
    let directory = config_path.as_deref().and_then(Path::parent);
    if let Some(directory) = directory {
        daemon.resolve_paths(directory);
    }
    options.apply_to(&mut daemon);
    daemon.layouts = daemon
        .layouts
        .or_else(|| directory.map(|p| p.join("layouts.toml")))
        .or_else(|| paths::layout_file(&env));
    daemon.hotkeys = daemon
        .hotkeys
        .or_else(|| directory.map(|p| p.join("hotkeys.toml")))
        .or_else(|| paths::hotkey_file(&env));
    daemon.rules = daemon
        .rules
        .or_else(|| directory.map(|p| p.join("rules.toml")))
        .or_else(|| paths::rules_file(&env));
    daemon.snapshot_dir = daemon
        .snapshot_dir
        .or_else(|| paths::snapshot_directory(&env));
    daemon.validate()?;
    Ok(Loaded {
        config_path,
        daemon,
        layouts_explicit,
        rules_explicit,
    })
}

pub fn validate(loaded: &Loaded) -> Result<Vec<String>, String> {
    let config = &loaded.daemon;
    let path = config
        .layouts
        .as_ref()
        .ok_or("no layouts path: set HOME or pass --layouts")?;
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound && !loaded.layouts_explicit => {
            String::new()
        }
        Err(error) => return Err(format!("{}: {error}", path.display())),
    };
    let file: LayoutFile = text
        .parse()
        .map_err(|error| format!("{}: {error}", path.display()))?;
    let warnings = file.warnings.iter().map(ToString::to_string).collect();
    if let Some(path) = &config.hotkeys {
        match fs::read_to_string(path) {
            Ok(text) => {
                let _: HotkeyFile = HotkeyFile::with_activation(&text, &config.activation_key)
                    .map_err(|error| format!("{}: {error}", path.display()))?;
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(format!("{}: {error}", path.display())),
        }
    }
    if let Some(path) = &config.rules {
        match fs::read_to_string(path) {
            Ok(text) => {
                let rules: RulesFile = text
                    .parse()
                    .map_err(|error| format!("{}: {error}", path.display()))?;
                paneleter_core::State::new(file.clone()).validate_display_rules(&rules)?;
            }
            Err(error)
                if error.kind() == std::io::ErrorKind::NotFound && !loaded.rules_explicit => {}
            Err(error) => return Err(format!("{}: {error}", path.display())),
        }
    }
    let directory = config
        .snapshot_dir
        .as_ref()
        .ok_or("no snapshot directory: set HOME or pass --snapshot-dir")?;
    if config.restore != "none" {
        let path = directory.join(format!("{}.json", config.restore));
        match fs::read_to_string(&path) {
            Ok(text) => {
                let _: Snapshot = text
                    .parse()
                    .map_err(|error| format!("{}: {error}", path.display()))?;
            }
            Err(error)
                if error.kind() == std::io::ErrorKind::NotFound && config.restore == "latest" => {}
            Err(error) => return Err(format!("{}: {error}", path.display())),
        }
    }
    Ok(warnings)
}

/// What a saved configuration changes in a running daemon.
#[derive(Debug, PartialEq)]
pub struct Update {
    pub config: DaemonConfig,
    /// The hotkey file resolved again, when the activation key changed.
    pub hotkeys: Option<HotkeyFile>,
}

/// Decides what to apply when the configuration changes from `current` to
/// `next` while running; `hotkeys` is the text of the hotkey file, if any.
/// Settings that act only at startup are not a change to apply.
pub fn update(
    current: &DaemonConfig,
    next: &DaemonConfig,
    hotkeys: Option<&str>,
) -> Result<Option<Update>, String> {
    let live = |config: &DaemonConfig| {
        (
            config.activation_key.clone(),
            config.indicators,
            config.borders.clone(),
            config.overlay.clone(),
            config.autosave_seconds,
        )
    };
    if live(current) == live(next) {
        return Ok(None);
    }
    let hotkeys = match hotkeys {
        Some(text) if current.activation_key != next.activation_key => Some(
            HotkeyFile::with_activation(text, &next.activation_key).map_err(|e| e.to_string())?,
        ),
        _ => None,
    };
    Ok(Some(Update {
        config: next.clone(),
        hotkeys,
    }))
}

pub fn initialize(
    options: &DaemonArgs,
    env: impl Fn(&str) -> Option<OsString>,
) -> Result<(), String> {
    let path = options
        .config
        .clone()
        .or_else(|| paths::config_file(&env))
        .ok_or("no configuration directory: set HOME or pass --config")?;
    let directory = path
        .parent()
        .ok_or("the configuration file needs a parent directory")?;
    fs::create_dir_all(directory).map_err(|error| format!("{}: {error}", directory.display()))?;
    for (path, text) in [
        (path.clone(), DEFAULT_CONFIG),
        (directory.join("layouts.toml"), DEFAULT_LAYOUTS),
        (directory.join("hotkeys.toml"), DEFAULT_HOTKEYS),
        (directory.join("rules.toml"), "version = 1\n"),
    ] {
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        match options.open(&path) {
            Ok(mut file) => {
                file.write_all(text.as_bytes())
                    .map_err(|error| format!("{}: {error}", path.display()))?;
                println!("created {}", path.display());
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                println!("kept {}", path.display())
            }
            Err(error) => return Err(format!("{}: {error}", path.display())),
        }
    }
    Ok(())
}
const DEFAULT_CONFIG: &str = "# Paths are relative to this file.\nactivation_key = \"alt\"\nindicators = true\nrestore = \"latest\"\nautosave_seconds = 2\napply_rules = false\n";
const DEFAULT_LAYOUTS: &str = "gap = { outer = 20, inner = 16 }\n";
const DEFAULT_HOTKEYS: &str = include_str!("settings/hotkeys.toml");

#[cfg(test)]
mod tests;
