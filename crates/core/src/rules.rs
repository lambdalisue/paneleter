//! Typed selection and frozen observation planning, without window-system calls.
use crate::{DisplayId, SavedFrame, WindowId};
use regex::Regex;
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::str::FromStr;

mod parse;

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(untagged)]
pub enum AttributeValue {
    String(String),
    Number(f64),
    Bool(bool),
}
pub type Attributes = BTreeMap<String, AttributeValue>;

#[derive(Debug, Clone)]
pub struct ObservedDisplay {
    pub id: DisplayId,
    pub attributes: Attributes,
}
impl ObservedDisplay {
    pub fn new(id: DisplayId, mut attributes: Attributes) -> Self {
        attributes.remove("orientation");
        attributes.remove("aspect_ratio");
        if let (Some(AttributeValue::Number(w)), Some(AttributeValue::Number(h))) =
            (attributes.get("size.width"), attributes.get("size.height"))
            && w.is_finite()
            && h.is_finite()
            && *w > 0.
            && *h > 0.
        {
            let value = if w > h {
                "landscape"
            } else if h > w {
                "portrait"
            } else {
                "square"
            };
            let ratio = w / h;
            if ratio.is_finite() {
                attributes.insert("aspect_ratio".into(), AttributeValue::Number(ratio));
            }
            attributes.insert("orientation".into(), AttributeValue::String(value.into()));
        }
        Self { id, attributes }
    }
}
#[derive(Debug, Clone)]
pub struct ObservedWindow {
    pub id: WindowId,
    pub attributes: Attributes,
}
#[derive(Debug, Clone, Default)]
pub struct RuleObservations {
    pub displays: Vec<ObservedDisplay>,
    pub windows: Vec<ObservedWindow>,
}

#[derive(Debug, Clone)]
pub enum Comparison {
    Equals(AttributeValue),
    Regex(Regex),
    AtLeast(f64),
    Range(f64, f64),
    Near(f64, f64),
}
impl PartialEq for Comparison {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Equals(a), Self::Equals(b)) => a == b,
            (Self::Regex(a), Self::Regex(b)) => a.as_str() == b.as_str(),
            (Self::AtLeast(a), Self::AtLeast(b)) => a == b,
            (Self::Range(a, b), Self::Range(c, d)) | (Self::Near(a, b), Self::Near(c, d)) => {
                a == c && b == d
            }
            _ => false,
        }
    }
}
#[derive(Debug, Clone, PartialEq)]
pub struct Condition {
    pub field: String,
    pub comparison: Comparison,
}
impl Condition {
    pub fn equals(field: &str, value: AttributeValue) -> Self {
        Self {
            field: field.into(),
            comparison: Comparison::Equals(value),
        }
    }
    pub fn matches(&self, attributes: &Attributes) -> bool {
        let Some(value) = attributes.get(&self.field) else {
            return false;
        };
        match (&self.comparison, value) {
            (Comparison::Equals(a), b) => a == b,
            (Comparison::Regex(pattern), AttributeValue::String(value)) => pattern.is_match(value),
            (Comparison::AtLeast(min), AttributeValue::Number(value)) => {
                value.is_finite() && value >= min
            }
            (Comparison::Range(min, max), AttributeValue::Number(value)) => {
                value.is_finite() && min <= value && value <= max
            }
            (Comparison::Near(center, tolerance), AttributeValue::Number(value)) => {
                value.is_finite() && (value - center).abs() <= *tolerance
            }
            _ => false,
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Selection {
    #[default]
    All,
    Unique,
}
#[derive(Debug, Clone, PartialEq)]
pub struct Selector {
    pub conditions: Vec<Condition>,
    pub selection: Selection,
}
impl Selector {
    fn indices<'a>(&self, attributes: impl Iterator<Item = &'a Attributes>) -> Vec<usize> {
        let matched: Vec<_> = attributes
            .enumerate()
            .filter(|(_, a)| self.conditions.iter().all(|condition| condition.matches(a)))
            .map(|(i, _)| i)
            .collect();
        if self.selection == Selection::Unique && matched.len() != 1 {
            Vec::new()
        } else {
            matched
        }
    }
}
#[derive(Debug, Clone, PartialEq)]
pub struct DisplayRule {
    pub name: String,
    pub selector: Selector,
    pub layout: Option<String>,
    pub layouts: Option<Vec<String>>,
}
#[derive(Debug, Clone, PartialEq)]
pub struct WindowRule {
    pub name: Option<String>,
    pub selector: Selector,
    pub display: String,
    pub panel: usize,
    pub captured: CapturedPlacement,
}
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CapturedPlacement {
    pub space: Option<u64>,
    pub raised: Option<u64>,
    pub placed: Option<u64>,
    pub restore: Option<SavedFrame>,
}
#[derive(Debug, Clone, PartialEq, Default)]
pub struct RuleSet {
    pub display_rules: Vec<DisplayRule>,
    pub window_rules: Vec<WindowRule>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleDiagnostic {
    pub rule: String,
    pub reason: String,
}
#[derive(Debug)]
pub struct PlannedLayout {
    pub display: DisplayId,
    pub layout: String,
    pub rule: String,
}
#[derive(Debug)]
pub struct PlannedPlacement {
    pub window: WindowId,
    pub display: DisplayId,
    pub panel: usize,
    pub captured: CapturedPlacement,
    pub rule: String,
}
#[derive(Debug, Default)]
pub struct RulePlan {
    pub layouts: Vec<PlannedLayout>,
    pub placements: Vec<PlannedPlacement>,
    pub diagnostics: Vec<RuleDiagnostic>,
}

impl RuleSet {
    pub fn display_families(
        &self,
        observations: &RuleObservations,
    ) -> BTreeMap<DisplayId, Vec<String>> {
        let mut families = BTreeMap::new();
        for rule in &self.display_rules {
            if let Some(layouts) = &rule.layouts {
                for i in rule
                    .selector
                    .indices(observations.displays.iter().map(|d| &d.attributes))
                {
                    families
                        .entry(observations.displays[i].id)
                        .or_insert_with(|| layouts.clone());
                }
            }
        }
        families
    }

    pub fn resolve(&self, observations: &RuleObservations) -> RulePlan {
        let mut plan = RulePlan::default();
        let mut bindings = BTreeMap::new();
        let mut laid_out = BTreeSet::new();
        for (index, rule) in self.display_rules.iter().enumerate() {
            let selected = rule
                .selector
                .indices(observations.displays.iter().map(|d| &d.attributes));
            if selected.is_empty() {
                plan.diagnostics.push(RuleDiagnostic {
                    rule: format!("display_rules[{index}] ({})", rule.name),
                    reason: "selector did not select a display (no match or nonunique selection)"
                        .into(),
                });
            }
            let ids: Vec<_> = selected
                .into_iter()
                .map(|i| observations.displays[i].id)
                .collect();
            if let Some(layout) = &rule.layout {
                for id in &ids {
                    if laid_out.insert(*id) {
                        plan.layouts.push(PlannedLayout {
                            display: *id,
                            layout: layout.clone(),
                            rule: format!("display_rules[{index}] ({})", rule.name),
                        });
                    }
                }
            }
            bindings.insert(&rule.name, ids);
        }
        let mut claimed = BTreeSet::new();
        for (index, rule) in self.window_rules.iter().enumerate() {
            let label = rule.name.as_ref().map_or_else(
                || format!("window_rules[{index}]"),
                |name| format!("window_rules[{index}] ({name})"),
            );
            let selected = rule
                .selector
                .indices(observations.windows.iter().map(|w| &w.attributes));
            if selected.is_empty() {
                plan.diagnostics.push(RuleDiagnostic {
                    rule: label.clone(),
                    reason: "selector did not select a window (no match or nonunique selection)"
                        .into(),
                });
            }
            for selected in selected {
                let id = observations.windows[selected].id;
                if !claimed.insert(id) {
                    continue;
                }
                let Some(ids) = bindings.get(&rule.display) else {
                    plan.diagnostics.push(RuleDiagnostic {
                        rule: label.clone(),
                        reason: "destination selector does not exist".into(),
                    });
                    continue;
                };
                let [display] = ids.as_slice() else {
                    plan.diagnostics.push(RuleDiagnostic {
                        rule: label.clone(),
                        reason: format!(
                            "destination selected {} displays; exactly one is required",
                            ids.len()
                        ),
                    });
                    continue;
                };
                plan.placements.push(PlannedPlacement {
                    window: id,
                    display: *display,
                    panel: rule.panel,
                    captured: rule.captured.clone(),
                    rule: label.clone(),
                });
            }
        }
        plan
    }
}
impl FromStr for RuleSet {
    type Err = String;
    fn from_str(text: &str) -> Result<Self, String> {
        parse::parse(text)
    }
}

#[cfg(test)]
mod tests;
