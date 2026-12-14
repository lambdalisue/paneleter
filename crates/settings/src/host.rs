use std::path::{Path, PathBuf};

use paneleter_core::Attributes;

/// Where the files the window edits live.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paths {
    pub config: PathBuf,
    pub layouts: PathBuf,
    pub hotkeys: PathBuf,
    pub rules: PathBuf,
    pub snapshots: PathBuf,
}

/// A connected display as the window shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct LiveDisplay {
    pub name: String,
    pub layout: Option<String>,
    pub family: Vec<String>,
    pub attributes: Attributes,
}

/// An open window as the window shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct LiveWindow {
    pub application: String,
    pub title: String,
    pub attributes: Attributes,
}

/// What the running Paneleter offers the settings window beyond its files.
pub trait Host {
    fn paths(&self) -> Paths;
    fn opens_at_login(&self) -> bool;
    fn set_opens_at_login(&self, open: bool) -> Result<(), String>;
    fn accessibility(&self) -> bool;
    fn open_accessibility_settings(&self);
    fn displays(&self) -> Vec<LiveDisplay>;
    fn windows(&self) -> Vec<LiveWindow>;
    /// Runs a command as `paneleter <command>` would.
    fn run(&self, command: &str) -> Result<(), String>;
    /// Releases the hotkeys while a new one is being recorded.
    fn record_hotkeys(&self, recording: bool);
    fn reveal(&self, path: &Path);
}
