use serde::Deserialize;
use std::path::{Path, PathBuf};
use std::str::FromStr;

/// Persistent daemon options. Window-system access belongs to the platform.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct DaemonConfig {
    pub activation_key: crate::Modifier,
    pub borders: crate::BorderConfig,
    pub layouts: Option<PathBuf>,
    pub hotkeys: Option<PathBuf>,
    pub rules: Option<PathBuf>,
    pub snapshot_dir: Option<PathBuf>,
    pub restore: String,
    pub apply_rules: bool,
    pub autosave_seconds: u64,
    pub indicators: bool,
}
impl Default for DaemonConfig {
    fn default() -> Self {
        Self {
            activation_key: crate::Modifier::Alt,
            borders: crate::BorderConfig::default(),
            layouts: None,
            hotkeys: None,
            rules: None,
            snapshot_dir: None,
            restore: "latest".into(),
            apply_rules: false,
            autosave_seconds: 2,
            indicators: true,
        }
    }
}
impl DaemonConfig {
    pub fn validate(&self) -> Result<(), String> {
        crate::snapshot_name(&self.restore)?;
        self.borders.validate()?;
        if self.activation_key == crate::Modifier::Shift {
            return Err("activation_key must be alt, ctrl, or super".into());
        }
        if self.autosave_seconds > 86400 {
            return Err("autosave interval must be between 0 and 86400 seconds".into());
        }
        for path in [
            &self.layouts,
            &self.hotkeys,
            &self.rules,
            &self.snapshot_dir,
        ]
        .into_iter()
        .flatten()
        {
            if path.as_os_str().is_empty() {
                return Err("configuration paths must not be empty".into());
            }
        }
        Ok(())
    }
    pub fn resolve_paths(&mut self, directory: &Path) {
        for path in [
            &mut self.layouts,
            &mut self.hotkeys,
            &mut self.rules,
            &mut self.snapshot_dir,
        ]
        .into_iter()
        .flatten()
        {
            if path.is_relative() {
                *path = directory.join(&*path);
            }
        }
    }
}
impl FromStr for DaemonConfig {
    type Err = String;
    fn from_str(text: &str) -> Result<Self, String> {
        let config: Self = toml::from_str(text).map_err(|error| error.to_string())?;
        config.validate()?;
        Ok(config)
    }
}

#[cfg(test)]
mod tests;
