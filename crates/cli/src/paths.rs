use std::ffi::OsString;
use std::path::PathBuf;

/// The layout file the daemon reads unless told otherwise, or `None` when
/// the environment names no home directory.
#[cfg(any(test, target_os = "macos"))]
pub fn layout_file(env: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    Some(directory(env)?.join("layouts.toml"))
}

/// The hotkey file the daemon reads unless told otherwise, or `None` when
/// the environment names no home directory.
#[cfg(any(test, target_os = "macos"))]
pub fn hotkey_file(env: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    Some(directory(env)?.join("hotkeys.toml"))
}

#[cfg(any(test, target_os = "macos"))]
fn directory(env: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    let set = |key: &str| env(key).filter(|value| !value.is_empty());
    let config = set("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| set("HOME").map(|home| PathBuf::from(home).join(".config")))?;
    Some(config.join("paneleter"))
}

#[cfg(any(test, target_os = "macos"))]
pub fn rules_file(env: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    Some(directory(env)?.join("rules.toml"))
}

#[cfg(any(test, target_os = "macos"))]
pub fn snapshot_directory(env: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    let set = |key: &str| env(key).filter(|value| !value.is_empty());
    let state = set("XDG_STATE_HOME")
        .map(PathBuf::from)
        .or_else(|| set("HOME").map(|home| PathBuf::from(home).join(".local/state")))?;
    Some(state.join("paneleter/snapshots"))
}

/// Where the daemon listens for commands. Outside a per-user runtime
/// directory, the user's name keeps two users' daemons apart.
pub fn socket(env: impl Fn(&str) -> Option<OsString>) -> PathBuf {
    let set = |key: &str| env(key).filter(|value| !value.is_empty());
    if let Some(runtime) = set("XDG_RUNTIME_DIR") {
        return PathBuf::from(runtime).join("paneleter.sock");
    }
    let temp = set("TMPDIR").map_or_else(|| PathBuf::from("/tmp"), PathBuf::from);
    let user = set("USER").map_or_else(String::new, |user| user.to_string_lossy().into_owned());
    temp.join(format!("paneleter-{user}.sock"))
}

#[cfg(test)]
mod tests;
