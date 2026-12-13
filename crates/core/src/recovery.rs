//! Portable placement rules and snapshot records. Native handles never persist.
use std::collections::BTreeSet;
use std::str::FromStr;

use crate::{Rect, WindowId};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WindowIdentity {
    pub app: String,
    pub bundle_id: Option<String>,
    pub pid: u32,
    pub number: Option<u32>,
    pub title: String,
}

impl WindowIdentity {
    fn same_app(&self, other: &Self) -> bool {
        match (&self.bundle_id, &other.bundle_id) {
            (Some(a), Some(b)) => a == b,
            _ => self.app == other.app,
        }
    }
    fn same_document(&self, other: &Self) -> bool {
        self.same_app(other) && self.title == other.title
    }
}

/// Reserve exact native identities first; ambiguous title fallbacks never guess.
pub fn match_windows(
    saved: &[WindowIdentity],
    live: &[(WindowId, WindowIdentity)],
) -> Vec<(usize, WindowId)> {
    let mut result = Vec::new();
    let mut used = BTreeSet::new();
    for (index, old) in saved.iter().enumerate() {
        if let Some((id, _)) = live.iter().find(|(id, new)| {
            !used.contains(id)
                && old.same_app(new)
                && old.pid == new.pid
                && old.number.is_some()
                && old.number == new.number
        }) {
            used.insert(*id);
            result.push((index, *id));
        }
    }
    let exact: BTreeSet<_> = result.iter().map(|(index, _)| *index).collect();
    for (index, old) in saved
        .iter()
        .enumerate()
        .filter(|(index, _)| !exact.contains(index))
    {
        if saved
            .iter()
            .enumerate()
            .filter(|(i, other)| !exact.contains(i) && old.same_document(other))
            .count()
            != 1
        {
            continue;
        }
        let candidates: Vec<_> = live
            .iter()
            .filter(|(id, new)| !used.contains(id) && old.same_document(new))
            .collect();
        if let [(id, _)] = candidates.as_slice() {
            used.insert(*id);
            result.push((index, *id));
        }
    }
    result.sort_by_key(|(index, _)| *index);
    result
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Snapshot {
    pub version: u32,
    pub displays: Vec<SavedDisplay>,
    pub windows: Vec<SavedWindow>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SavedDisplay {
    pub name: String,
    pub layout: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SavedWindow {
    pub identity: WindowIdentity,
    pub display: String,
    pub space: u64,
    pub panel: usize,
    pub raised: u64,
    pub placed: u64,
    pub restore: Option<SavedFrame>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SavedFrame {
    pub space: u64,
    pub frame: Rect,
}

impl Snapshot {
    pub fn to_json(&self) -> Result<String, String> {
        serde_json::to_string(self).map_err(|error| error.to_string())
    }
}
impl FromStr for Snapshot {
    type Err = String;
    fn from_str(text: &str) -> Result<Self, String> {
        let snapshot: Self = serde_json::from_str(text).map_err(|error| error.to_string())?;
        if snapshot.version != 1 {
            return Err(format!("unsupported snapshot version {}", snapshot.version));
        }
        let mut displays = BTreeSet::new();
        for display in &snapshot.displays {
            if !displays.insert(&display.name) {
                return Err(format!("duplicate snapshot display {}", display.name));
            }
        }
        for window in &snapshot.windows {
            if window.panel == 0 || !displays.contains(&window.display) {
                return Err("a snapshot window needs a display and positive panel number".into());
            }
            if window
                .restore
                .as_ref()
                .is_some_and(|r| r.frame.w <= 0 || r.frame.h <= 0)
            {
                return Err("a restore frame must have a positive size".into());
            }
        }
        Ok(snapshot)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RulesFile {
    #[serde(default)]
    pub rules: Vec<PlacementRule>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlacementRule {
    pub app: Option<String>,
    pub bundle_id: Option<String>,
    pub title: Option<String>,
    pub title_contains: Option<String>,
    pub display: String,
    pub panel: usize,
}

impl RulesFile {
    pub fn destination(&self, window: &WindowIdentity) -> Option<&PlacementRule> {
        self.rules.iter().find(|rule| {
            rule.app.as_ref().is_none_or(|value| *value == window.app)
                && rule
                    .bundle_id
                    .as_ref()
                    .is_none_or(|value| window.bundle_id.as_ref() == Some(value))
                && rule
                    .title
                    .as_ref()
                    .is_none_or(|value| *value == window.title)
                && rule
                    .title_contains
                    .as_ref()
                    .is_none_or(|value| window.title.contains(value))
        })
    }
}
impl FromStr for RulesFile {
    type Err = String;
    fn from_str(text: &str) -> Result<Self, String> {
        let file: Self = toml::from_str(text).map_err(|error| error.to_string())?;
        for rule in &file.rules {
            let selectors = [
                &rule.app,
                &rule.bundle_id,
                &rule.title,
                &rule.title_contains,
            ];
            if selectors.iter().all(|field| field.is_none())
                || selectors
                    .iter()
                    .any(|field| field.as_ref().is_some_and(String::is_empty))
            {
                return Err("each rule needs at least one nonempty match field".into());
            }
            if rule.panel == 0 || rule.display.is_empty() {
                return Err("each rule needs a display and positive panel number".into());
            }
        }
        Ok(file)
    }
}

#[derive(Debug, Default)]
pub struct RecoveryOutcome {
    pub effects: Vec<crate::Effect>,
    pub applied: usize,
    pub skipped: usize,
}

#[cfg(test)]
mod tests;
