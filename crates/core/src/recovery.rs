//! Snapshot storage records normalize into ordinary placement rules.
use crate::{
    AttributeValue, Attributes, CapturedPlacement, Condition, DisplayRule, Effect, Rect,
    RuleDiagnostic, RuleSet, Selection, Selector, WindowRule,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::str::FromStr;

pub type RulesFile = RuleSet;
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
    pub fn attributes(&self) -> Attributes {
        let mut attributes = Attributes::from([
            (
                "application.name".into(),
                AttributeValue::String(self.app.clone()),
            ),
            (
                "application.process_id".into(),
                AttributeValue::Number(self.pid.into()),
            ),
            ("title".into(), AttributeValue::String(self.title.clone())),
        ]);
        if let Some(id) = &self.bundle_id {
            attributes.insert(
                "application.identifier".into(),
                AttributeValue::String(id.clone()),
            );
        }
        if let Some(id) = self.number {
            attributes.insert("identifier".into(), AttributeValue::String(id.to_string()));
        }
        attributes
    }
    pub fn selector(&self) -> Selector {
        let mut conditions = Vec::new();
        if let Some(id) = &self.bundle_id {
            conditions.push(Condition::equals(
                "application.identifier",
                AttributeValue::String(id.clone()),
            ));
        } else {
            conditions.push(Condition::equals(
                "application.name",
                AttributeValue::String(self.app.clone()),
            ));
        }
        conditions.push(Condition::equals(
            "application.process_id",
            AttributeValue::Number(self.pid.into()),
        ));
        if let Some(id) = self.number {
            conditions.push(Condition::equals(
                "identifier",
                AttributeValue::String(id.to_string()),
            ));
        } else {
            conditions.push(Condition::equals(
                "title",
                AttributeValue::String(self.title.clone()),
            ));
        }
        Selector {
            conditions,
            selection: Selection::Unique,
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SavedDisplay {
    pub name: String,
    pub layout: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub identifier: Option<String>,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SavedFrame {
    pub space: u64,
    pub frame: Rect,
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display_identifier: Option<String>,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Snapshot {
    pub version: u32,
    pub displays: Vec<SavedDisplay>,
    pub windows: Vec<SavedWindow>,
}
impl Snapshot {
    /// Keep records whose windows have not been discovered yet. Ambiguous
    /// identities remain ordinary skipped matches rather than deferred actions.
    pub fn unobserved(&self, observations: &crate::RuleObservations) -> Self {
        let mut pending = self.clone();
        pending.windows.retain(|saved| {
            let selector = saved.identity.selector();
            !observations.windows.iter().any(|window| {
                selector
                    .conditions
                    .iter()
                    .all(|condition| condition.matches(&window.attributes))
            })
        });
        pending
    }

    /// A fresh capture owns current placements; deferred records fill only gaps.
    pub fn merge_into(&self, current: &mut Self) {
        for saved in &self.windows {
            let selector = saved.identity.selector();
            if !current.windows.iter().any(|window| {
                selector
                    .conditions
                    .iter()
                    .all(|condition| condition.matches(&window.identity.attributes()))
            }) {
                current.windows.push(saved.clone());
            }
        }
        for saved in &self.displays {
            if !current.displays.iter().any(|display| {
                match (&saved.identifier, &display.identifier) {
                    (Some(a), Some(b)) => a == b,
                    _ => saved.name == display.name,
                }
            }) {
                current.displays.push(saved.clone());
            }
        }
    }

    pub fn to_json(&self) -> Result<String, String> {
        serde_json::to_string(self).map_err(|e| e.to_string())
    }
    pub fn to_rules(&self) -> RuleSet {
        let display_rules = self
            .displays
            .iter()
            .enumerate()
            .map(|(index, display)| DisplayRule {
                name: format!("snapshot-display-{index}"),
                layouts: None,
                selector: Selector {
                    conditions: vec![if let Some(id) = &display.identifier {
                        Condition::equals("identifier", AttributeValue::String(id.clone()))
                    } else {
                        Condition::equals("name", AttributeValue::String(display.name.clone()))
                    }],
                    selection: Selection::Unique,
                },
                layout: Some(display.layout.clone()),
            })
            .collect();
        let window_rules = self
            .windows
            .iter()
            .enumerate()
            .map(|(index, window)| {
                let display = self.displays.iter().position(|display| {
                    if let Some(id) = &window.display_identifier {
                        display.identifier.as_ref() == Some(id)
                    } else {
                        display.name == window.display
                    }
                });
                WindowRule {
                    name: Some(format!("snapshot-window-{index}")),
                    selector: window.identity.selector(),
                    display: display.map_or_else(
                        || "unavailable-snapshot-display".into(),
                        |index| format!("snapshot-display-{index}"),
                    ),
                    panel: window.panel,
                    captured: CapturedPlacement {
                        space: Some(window.space),
                        raised: Some(window.raised),
                        placed: Some(window.placed),
                        restore: window.restore.clone(),
                    },
                }
            })
            .collect();
        RuleSet {
            display_rules,
            window_rules,
        }
    }
    fn validate(&self) -> Result<(), String> {
        if self.version != 3 {
            return Err(format!("unsupported snapshot version {}", self.version));
        }
        let mut ids = BTreeSet::new();
        for display in &self.displays {
            let key = display.identifier.as_deref().unwrap_or(&display.name);
            if key.is_empty() || display.layout.is_empty() || !ids.insert(key) {
                return Err("snapshot displays need unique identities and a layout".into());
            }
        }
        for window in &self.windows {
            let exists = self.displays.iter().any(|display| {
                if let Some(id) = &window.display_identifier {
                    display.identifier.as_ref() == Some(id)
                } else {
                    display.name == window.display
                }
            });
            if window.panel == 0 || !exists {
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
        Ok(())
    }
}
impl FromStr for Snapshot {
    type Err = String;
    fn from_str(text: &str) -> Result<Self, String> {
        let value: serde_json::Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
        let mut snapshot = if value.get("version").and_then(|v| v.as_u64()) == Some(2) {
            let old: LegacyRules = serde_json::from_value(value).map_err(|e| e.to_string())?;
            let windows = old
                .rules
                .into_iter()
                .map(|rule| {
                    Ok(SavedWindow {
                        identity: rule.identity.ok_or("captured rule has no identity")?,
                        display: rule.display,
                        space: rule.space.ok_or("captured rule has no Space")?,
                        panel: rule.panel,
                        raised: rule.raised.unwrap_or(0),
                        placed: rule.placed.unwrap_or(0),
                        restore: rule.restore,
                        display_identifier: None,
                    })
                })
                .collect::<Result<_, String>>()?;
            Snapshot {
                version: 3,
                displays: old.displays,
                windows,
            }
        } else {
            serde_json::from_value(value).map_err(|e| e.to_string())?
        };
        if snapshot.version == 1 {
            snapshot.version = 3;
        }
        snapshot.validate()?;
        Ok(snapshot)
    }
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct LegacyRules {
    version: Option<u32>,
    #[serde(default)]
    displays: Vec<SavedDisplay>,
    #[serde(default)]
    rules: Vec<LegacyRule>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LegacyRule {
    app: Option<String>,
    bundle_id: Option<String>,
    title: Option<String>,
    title_contains: Option<String>,
    identity: Option<WindowIdentity>,
    display: String,
    panel: usize,
    space: Option<u64>,
    raised: Option<u64>,
    placed: Option<u64>,
    restore: Option<SavedFrame>,
}
pub(crate) fn legacy_rules(text: &str) -> Result<RuleSet, String> {
    let old: LegacyRules = toml::from_str(text).map_err(|e| e.to_string())?;
    if old.version.is_some_and(|v| v != 2) {
        return Err("unsupported legacy rule file version".into());
    }
    let mut names = Vec::new();
    for name in old
        .displays
        .iter()
        .map(|d| &d.name)
        .chain(old.rules.iter().map(|r| &r.display))
    {
        if !names.contains(name) {
            names.push(name.clone());
        }
    }
    let display_rules = names
        .iter()
        .enumerate()
        .map(|(i, name)| DisplayRule {
            name: format!("legacy-display-{i}"),
            layouts: None,
            selector: Selector {
                conditions: vec![Condition::equals(
                    "name",
                    AttributeValue::String(name.clone()),
                )],
                selection: Selection::Unique,
            },
            layout: old
                .displays
                .iter()
                .find(|d| d.name == *name)
                .map(|d| d.layout.clone()),
        })
        .collect();
    let mut window_rules = Vec::new();
    for rule in old.rules {
        let mut conditions = rule
            .identity
            .as_ref()
            .map_or_else(Vec::new, |id| id.selector().conditions);
        for (field, value) in [
            ("application.name", rule.app),
            ("application.identifier", rule.bundle_id),
            ("title", rule.title),
        ] {
            if let Some(value) = value {
                if value.is_empty() {
                    return Err("legacy match fields must not be empty".into());
                }
                conditions.push(Condition::equals(field, AttributeValue::String(value)));
            }
        }
        if let Some(value) = rule.title_contains {
            if value.is_empty() {
                return Err("legacy match fields must not be empty".into());
            }
            conditions.push(Condition {
                field: "title".into(),
                comparison: crate::Comparison::Regex(
                    regex::Regex::new(&regex::escape(&value)).map_err(|e| e.to_string())?,
                ),
            });
        }
        if conditions.is_empty() || rule.display.is_empty() || rule.panel == 0 {
            return Err("legacy rules need match fields, a display, and a positive panel".into());
        }
        let index = names
            .iter()
            .position(|name| *name == rule.display)
            .expect("collected destination");
        window_rules.push(WindowRule {
            name: None,
            selector: Selector {
                conditions,
                selection: if rule.identity.is_some() {
                    Selection::Unique
                } else {
                    Selection::All
                },
            },
            display: format!("legacy-display-{index}"),
            panel: rule.panel,
            captured: CapturedPlacement {
                space: rule.space,
                raised: rule.raised,
                placed: rule.placed,
                restore: rule.restore,
            },
        });
    }
    Ok(RuleSet {
        display_rules,
        window_rules,
    })
}
#[derive(Debug, Default)]
pub struct RecoveryOutcome {
    pub effects: Vec<Effect>,
    pub applied: usize,
    pub skipped: usize,
    pub layouts_applied: usize,
    pub diagnostics: Vec<RuleDiagnostic>,
}

#[cfg(test)]
mod tests;

pub fn snapshot_name(name: &str) -> Result<(), String> {
    if name.is_empty()
        || name.len() > 128
        || !name
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
    {
        return Err("snapshot names use 1-128 ASCII letters, digits, `_`, or `-`".into());
    }
    Ok(())
}
