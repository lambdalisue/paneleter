use paneleter_core::{AttributeValue, Attributes, DisplayShape};

use crate::{Comparison, Condition, DisplayRule, Selection};

/// What gives a display its layouts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayoutSource {
    /// The personal display rule at this index.
    Rule(usize),
    /// The built-in rule for this shape, as no personal rule fits.
    BuiltIn(DisplayShape),
    /// Nothing: no rule fits and the display's size is unknown.
    Nothing,
}

/// What gives `displays[display]` its layouts, with `rules` in file order:
/// the first rule with layouts whose conditions single it out, as Paneleter
/// applies them, or else the built-in rule for its shape.
pub fn layout_source(
    rules: &[DisplayRule],
    displays: &[&Attributes],
    display: usize,
) -> LayoutSource {
    let fits = |rule: &DisplayRule| {
        if rule.conditions.is_empty() {
            return false;
        }
        let found: Vec<usize> = displays
            .iter()
            .enumerate()
            .filter(|(_, attributes)| rule.conditions.iter().all(|c| c.matches(attributes)))
            .map(|(i, _)| i)
            .collect();
        found.contains(&display) && (rule.selection != Selection::Unique || found.len() == 1)
    };
    if let Some(index) = rules
        .iter()
        .position(|rule| !rule.layouts.is_empty() && fits(rule))
    {
        return LayoutSource::Rule(index);
    }
    let number = |key: &str| match displays.get(display).and_then(|a| a.get(key)) {
        Some(AttributeValue::Number(value)) => *value,
        _ => f64::NAN,
    };
    DisplayShape::of(number("size.width"), number("size.height"))
        .map_or(LayoutSource::Nothing, LayoutSource::BuiltIn)
}

/// A personal display rule that does what the built-in rule for `shape`
/// does, to start changing it from.
pub fn built_in_rule(shape: DisplayShape) -> DisplayRule {
    let (name, condition) = match shape {
        DisplayShape::Portrait => (
            "portrait-displays",
            Condition::new("orientation", Comparison::Equals("portrait".into())),
        ),
        DisplayShape::Wide => (
            "wide-displays",
            Condition::new("aspect_ratio", Comparison::AtLeast(2.)),
        ),
        // Ratios are inclusive at both ends, so the bound stops just short
        // of 2, where the wide rule takes over.
        DisplayShape::Regular => (
            "regular-displays",
            Condition::new("aspect_ratio", Comparison::Range(1., 1.999)),
        ),
    };
    DisplayRule {
        name: name.into(),
        selection: Selection::All,
        conditions: vec![condition],
        layouts: shape
            .layouts()
            .iter()
            .map(|&layout| layout.into())
            .collect(),
        layout: None,
    }
}
