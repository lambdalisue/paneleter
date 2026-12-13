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

/// A snapshot is a rule set generated from the current placements.
pub type Snapshot = RulesFile;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DisplayRule {
    pub name: String,
    pub layout: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SavedFrame {
    pub space: u64,
    pub frame: Rect,
}

fn rules_version() -> u32 {
    2
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RulesFile {
    #[serde(default = "rules_version")]
    pub version: u32,
    #[serde(default)]
    pub displays: Vec<DisplayRule>,
    #[serde(default)]
    pub rules: Vec<PlacementRule>,
}
impl Default for RulesFile {
    fn default() -> Self {
        Self {
            version: rules_version(),
            displays: Vec::new(),
            rules: Vec::new(),
        }
    }
}

/// Selectors and placement actions are shared by handwritten and captured rules.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlacementRule {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub app: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bundle_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title_contains: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub identity: Option<WindowIdentity>,
    pub display: String,
    pub panel: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub space: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub raised: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub placed: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub restore: Option<SavedFrame>,
}
impl PlacementRule {
    fn matches_fields(&self, window: &WindowIdentity) -> bool {
        self.app.as_ref().is_none_or(|value| *value == window.app)
            && self
                .bundle_id
                .as_ref()
                .is_none_or(|value| window.bundle_id.as_ref() == Some(value))
            && self
                .title
                .as_ref()
                .is_none_or(|value| *value == window.title)
            && self
                .title_contains
                .as_ref()
                .is_none_or(|value| window.title.contains(value))
    }
}

impl RulesFile {
    pub fn to_json(&self) -> Result<String, String> {
        serde_json::to_string(self).map_err(|error| error.to_string())
    }

    /// The first matching rule for each existing window, resolving all precise
    /// selectors together so native IDs reserve windows before title fallbacks.
    pub fn assignments(&self, live: &[(WindowId, WindowIdentity)]) -> Vec<(usize, WindowId)> {
        let precise: Vec<_> = self
            .rules
            .iter()
            .enumerate()
            .filter_map(|(index, rule)| rule.identity.clone().map(|identity| (index, identity)))
            .collect();
        let identities: Vec<_> = precise
            .iter()
            .map(|(_, identity)| identity.clone())
            .collect();
        let exact: BTreeSet<_> = match_windows(&identities, live)
            .into_iter()
            .map(|(index, id)| (precise[index].0, id))
            .collect();
        live.iter()
            .filter_map(|(id, identity)| {
                self.rules
                    .iter()
                    .enumerate()
                    .find(|(index, rule)| {
                        rule.matches_fields(identity)
                            && (rule.identity.is_none() || exact.contains(&(*index, *id)))
                    })
                    .map(|(index, _)| (index, *id))
            })
            .collect()
    }

    fn validate(&self) -> Result<(), String> {
        if self.version != rules_version() {
            return Err(format!("unsupported rule set version {}", self.version));
        }
        let mut displays = BTreeSet::new();
        for display in &self.displays {
            if display.name.is_empty()
                || display.layout.is_empty()
                || !displays.insert(&display.name)
            {
                return Err("display rules need unique names and a layout".into());
            }
        }
        for rule in &self.rules {
            let fields = [
                &rule.app,
                &rule.bundle_id,
                &rule.title,
                &rule.title_contains,
            ];
            if (rule.identity.is_none() && fields.iter().all(|field| field.is_none()))
                || fields
                    .iter()
                    .any(|field| field.as_ref().is_some_and(String::is_empty))
            {
                return Err("each rule needs at least one nonempty match field".into());
            }
            if rule.panel == 0 || rule.display.is_empty() {
                return Err("each rule needs a display and positive panel number".into());
            }
            if rule
                .restore
                .as_ref()
                .is_some_and(|r| r.frame.w <= 0 || r.frame.h <= 0)
            {
                return Err("a restore frame must have a positive size".into());
            }
        }
        Ok(())
    }
}
impl FromStr for RulesFile {
    type Err = String;
    fn from_str(text: &str) -> Result<Self, String> {
        let rules: Self = if text.trim_start().starts_with('{') {
            let value: serde_json::Value =
                serde_json::from_str(text).map_err(|error| error.to_string())?;
            if value.get("version").and_then(|value| value.as_u64()) == Some(1) {
                let old: LegacySnapshot =
                    serde_json::from_value(value).map_err(|error| error.to_string())?;
                Self {
                    version: rules_version(),
                    displays: old.displays,
                    rules: old
                        .windows
                        .into_iter()
                        .map(|window| PlacementRule {
                            identity: Some(window.identity),
                            display: window.display,
                            panel: window.panel,
                            space: Some(window.space),
                            raised: Some(window.raised),
                            placed: Some(window.placed),
                            restore: window.restore,
                            ..PlacementRule::default()
                        })
                        .collect(),
                }
            } else {
                serde_json::from_value(value).map_err(|error| error.to_string())?
            }
        } else {
            toml::from_str(text).map_err(|error| error.to_string())?
        };
        rules.validate()?;
        Ok(rules)
    }
}

// Read compatibility for the separately modelled snapshot format shipped first.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LegacySnapshot {
    #[serde(rename = "version")]
    _version: u32,
    displays: Vec<DisplayRule>,
    windows: Vec<LegacyWindow>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LegacyWindow {
    identity: WindowIdentity,
    display: String,
    space: u64,
    panel: usize,
    raised: u64,
    placed: u64,
    restore: Option<SavedFrame>,
}

#[derive(Debug, Default)]
pub struct RecoveryOutcome {
    pub effects: Vec<crate::Effect>,
    pub applied: usize,
    pub skipped: usize,
}

#[cfg(test)]
mod tests;
