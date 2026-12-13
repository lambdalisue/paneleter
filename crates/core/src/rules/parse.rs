use super::*;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    version: u32,
    #[serde(default)]
    display_rules: Vec<Display>,
    #[serde(default)]
    window_rules: Vec<Window>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Display {
    name: String,
    #[serde(rename = "match")]
    conditions: Vec<RawCondition>,
    #[serde(default)]
    selection: Selection,
    layout: Option<String>,
    layouts: Option<Vec<String>>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Window {
    name: Option<String>,
    #[serde(rename = "match")]
    conditions: Vec<RawCondition>,
    #[serde(default)]
    selection: Selection,
    display: String,
    panel: usize,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawCondition {
    field: String,
    equals: Option<AttributeValue>,
    regex: Option<String>,
    range: Option<Vec<f64>>,
    at_least: Option<f64>,
    near: Option<f64>,
    tolerance: Option<f64>,
}
#[derive(Clone, Copy)]
enum Kind {
    String,
    Number,
    Bool,
}
fn kind(field: &str, display: bool) -> Result<Option<Kind>, String> {
    let common = if display {
        match field {
            "identifier" | "name" | "orientation" => Some(Kind::String),
            "aspect_ratio"
            | "position.x"
            | "position.y"
            | "size.width"
            | "size.height"
            | "work_area.position.x"
            | "work_area.position.y"
            | "work_area.size.width"
            | "work_area.size.height" => Some(Kind::Number),
            _ => None,
        }
    } else {
        match field {
            "application.identifier" | "application.name" | "identifier" | "title" => {
                Some(Kind::String)
            }
            "application.process_id"
            | "position.x"
            | "position.y"
            | "size.width"
            | "size.height" => Some(Kind::Number),
            _ => None,
        }
    };
    if common.is_some() {
        return Ok(common);
    }
    let components: Vec<_> = field.split('.').collect();
    if components.len() >= 3
        && components[0] == "metadata"
        && components.iter().all(|c| !c.is_empty())
    {
        return Ok(match field {
            "metadata.macos.role" | "metadata.macos.subrole" => Some(Kind::String),
            "metadata.macos.minimized"
            | "metadata.macos.hidden"
            | "metadata.macos.builtin"
            | "metadata.macos.main" => Some(Kind::Bool),
            "metadata.macos.rotation"
            | "metadata.macos.vendor_id"
            | "metadata.macos.model_id"
            | "metadata.macos.serial_number"
            | "metadata.macos.pixel_width"
            | "metadata.macos.pixel_height" => Some(Kind::Number),
            _ => None,
        });
    }
    Err(format!("unknown attribute `{field}`"))
}
fn condition(raw: RawCondition, display: bool) -> Result<Condition, String> {
    let field_kind = kind(&raw.field, display)?;
    if [
        raw.equals.is_some(),
        raw.at_least.is_some(),
        raw.regex.is_some(),
        raw.range.is_some(),
        raw.near.is_some(),
    ]
    .into_iter()
    .filter(|v| *v)
    .count()
        != 1
    {
        return Err("a condition needs exactly one comparison".into());
    }
    if raw.tolerance.is_some() != raw.near.is_some() {
        return Err("near and tolerance must be provided together".into());
    }
    let comparison = if let Some(value) = raw.equals {
        let valid = match (&value, field_kind) {
            (AttributeValue::Number(value), None | Some(Kind::Number)) => value.is_finite(),
            (AttributeValue::String(_), None | Some(Kind::String))
            | (AttributeValue::Bool(_), None | Some(Kind::Bool)) => true,
            _ => false,
        };
        if !valid {
            return Err("equals has an incompatible or nonfinite value".into());
        }
        Comparison::Equals(value)
    } else if let Some(pattern) = raw.regex {
        if matches!(field_kind, Some(Kind::Number | Kind::Bool)) {
            return Err("regex needs a string attribute".into());
        }
        Comparison::Regex(
            Regex::new(&pattern).map_err(|error| format!("invalid regular expression: {error}"))?,
        )
    } else {
        if matches!(field_kind, Some(Kind::String | Kind::Bool)) {
            return Err("numeric comparisons need a numeric attribute".into());
        }
        if let Some(min) = raw.at_least {
            if !min.is_finite() {
                return Err("at_least needs a finite bound".into());
            }
            Comparison::AtLeast(min)
        } else if let Some(values) = raw.range {
            let [min, max] = values.as_slice() else {
                return Err("range needs exactly two bounds".into());
            };
            if !min.is_finite() || !max.is_finite() || min > max {
                return Err("range bounds must be finite and ordered".into());
            }
            Comparison::Range(*min, *max)
        } else {
            let value = raw.near.expect("validated comparison");
            let tolerance = raw.tolerance.expect("validated tolerance");
            if !value.is_finite()
                || !tolerance.is_finite()
                || tolerance < 0.
                || !(value - tolerance).is_finite()
                || !(value + tolerance).is_finite()
            {
                return Err("near needs finite bounds and a nonnegative tolerance".into());
            }
            Comparison::Near(value, tolerance)
        }
    };
    Ok(Condition {
        field: raw.field,
        comparison,
    })
}
fn selector(
    raw: Vec<RawCondition>,
    selection: Selection,
    display: bool,
) -> Result<Selector, String> {
    if raw.is_empty() {
        return Err("a selector must contain at least one condition".into());
    }
    let conditions = raw
        .into_iter()
        .enumerate()
        .map(|(index, raw)| condition(raw, display).map_err(|e| format!("match[{index}]: {e}")))
        .collect::<Result<_, _>>()?;
    Ok(Selector {
        conditions,
        selection,
    })
}
pub(super) fn parse(text: &str) -> Result<RuleSet, String> {
    let root: toml::Value = toml::from_str(text).map_err(|error| error.to_string())?;
    let table = root.as_table().ok_or("a rule file must be a table")?;
    if table.is_empty() || table.contains_key("rules") {
        return crate::recovery::legacy_rules(text);
    }
    let file: File = toml::from_str(text).map_err(|error| error.to_string())?;
    if file.version != 1 {
        return Err(format!("unsupported rule file version {}", file.version));
    }
    let mut names = BTreeSet::new();
    let mut display_rules = Vec::new();
    for (index, raw) in file.display_rules.into_iter().enumerate() {
        if raw.name.is_empty()
            || !names.insert(raw.name.clone())
            || raw.layout.as_ref().is_some_and(String::is_empty)
        {
            return Err(format!(
                "display_rules[{index}]: display names must be nonempty and unique and layout names must be nonempty"
            ));
        }
        if let Some(layouts) = &raw.layouts {
            let unique: BTreeSet<_> = layouts.iter().collect();
            if layouts.is_empty()
                || unique.len() != layouts.len()
                || layouts.iter().any(String::is_empty)
                || raw
                    .layout
                    .as_ref()
                    .is_some_and(|name| !layouts.contains(name))
            {
                return Err(format!(
                    "display_rules[{index}]: layouts must be nonempty, unique, and include any explicit selection"
                ));
            }
        }
        let selector = selector(raw.conditions, raw.selection, true)
            .map_err(|e| format!("display_rules[{index}]: {e}"))?;
        display_rules.push(DisplayRule {
            name: raw.name,
            selector,
            layout: raw.layout,
            layouts: raw.layouts,
        });
    }
    let mut window_names = BTreeSet::new();
    let mut window_rules = Vec::new();
    for (index, raw) in file.window_rules.into_iter().enumerate() {
        if raw
            .name
            .as_ref()
            .is_some_and(|name| name.is_empty() || !window_names.insert(name.clone()))
        {
            return Err(format!(
                "window_rules[{index}]: window rule names must be nonempty and unique"
            ));
        }
        if !names.contains(&raw.display) || raw.panel == 0 {
            return Err(format!(
                "window_rules[{index}]: destination must name a display rule and positive panel"
            ));
        }
        let selector = selector(raw.conditions, raw.selection, false)
            .map_err(|e| format!("window_rules[{index}]: {e}"))?;
        window_rules.push(WindowRule {
            name: raw.name,
            selector,
            display: raw.display,
            panel: raw.panel,
            captured: CapturedPlacement::default(),
        });
    }
    Ok(RuleSet {
        display_rules,
        window_rules,
    })
}
