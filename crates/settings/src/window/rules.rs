use dioxus::prelude::*;

use super::widgets::Invalid;
use super::{Store, host};
use paneleter_core::DisplayShape;

use crate::{
    Comparison, Condition, DisplayRule, LayoutSource, Scalar, Selection, WindowRule, built_in_rule,
    layout_source,
};

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Text,
    Orientation,
    Number,
}

const DISPLAY_FIELDS: &[(&str, &str, Kind)] = &[
    ("name", "Display name", Kind::Text),
    ("orientation", "Orientation", Kind::Orientation),
    ("aspect_ratio", "Aspect ratio", Kind::Number),
    ("size.width", "Width", Kind::Number),
    ("size.height", "Height", Kind::Number),
    ("position.x", "Position x", Kind::Number),
    ("position.y", "Position y", Kind::Number),
    ("work_area.size.width", "Usable width", Kind::Number),
    ("work_area.size.height", "Usable height", Kind::Number),
    ("work_area.position.x", "Usable area x", Kind::Number),
    ("work_area.position.y", "Usable area y", Kind::Number),
    ("identifier", "Identifier", Kind::Text),
];

const WINDOW_FIELDS: &[(&str, &str, Kind)] = &[
    ("application.name", "App name", Kind::Text),
    ("application.identifier", "App identifier", Kind::Text),
    ("title", "Window title", Kind::Text),
    ("size.width", "Width", Kind::Number),
    ("size.height", "Height", Kind::Number),
    ("position.x", "Position x", Kind::Number),
    ("position.y", "Position y", Kind::Number),
    ("application.process_id", "Process ID", Kind::Number),
    ("identifier", "Window identifier", Kind::Text),
];

const METADATA: &str = "metadata";

fn kind(fields: &[(&str, &str, Kind)], field: &str) -> Kind {
    fields
        .iter()
        .find(|(path, _, _)| *path == field)
        .map(|(_, _, kind)| *kind)
        .unwrap_or(Kind::Text)
}

fn label(fields: &[(&str, &str, Kind)], field: &str) -> String {
    fields
        .iter()
        .find(|(path, _, _)| *path == field)
        .map(|(_, label, _)| label.to_lowercase())
        .unwrap_or_else(|| field.to_owned())
}

fn number_text(value: f64) -> String {
    format!("{value}")
}

/// A condition as a short phrase, for the list of rules.
fn phrase(fields: &[(&str, &str, Kind)], condition: &Condition) -> String {
    let what = label(fields, &condition.field);
    let how = match &condition.comparison {
        Comparison::Equals(Scalar::Text(text)) => format!("is {text}"),
        Comparison::Equals(Scalar::Number(value)) => format!("is {}", number_text(*value)),
        Comparison::Equals(Scalar::Bool(flag)) => format!("is {flag}"),
        Comparison::Regex(pattern) => format!("matches /{pattern}/"),
        Comparison::AtLeast(min) => format!("≥ {}", number_text(*min)),
        Comparison::Range(min, max) => format!("{}…{}", number_text(*min), number_text(*max)),
        Comparison::Near(center, tolerance) => {
            format!("≈ {} ±{}", number_text(*center), number_text(*tolerance))
        }
    };
    format!("{what} {how}")
}

fn sentence(fields: &[(&str, &str, Kind)], conditions: &[Condition]) -> String {
    if conditions.is_empty() {
        return "no conditions yet".into();
    }
    conditions
        .iter()
        .map(|condition| phrase(fields, condition))
        .collect::<Vec<_>>()
        .join(" and ")
}

fn fresh(fields: &[(&str, &str, Kind)], field: &str) -> Condition {
    let comparison = match kind(fields, field) {
        Kind::Text => Comparison::Equals(Scalar::Text(String::new())),
        Kind::Orientation => Comparison::Equals("landscape".into()),
        Kind::Number => Comparison::Equals(Scalar::Number(0.)),
    };
    Condition::new(field, comparison)
}

/// Picks what is matched: the live targets each condition list selects.
fn matched<'a>(
    targets: impl Iterator<Item = (&'a str, &'a paneleter_core::Attributes)>,
    conditions: &[Condition],
    selection: Selection,
) -> Vec<&'a str> {
    if conditions.is_empty() {
        return Vec::new();
    }
    let found: Vec<&str> = targets
        .filter(|(_, attributes)| conditions.iter().all(|c| c.matches(attributes)))
        .map(|(name, _)| name)
        .collect();
    if selection == Selection::Unique && found.len() != 1 {
        Vec::new()
    } else {
        found
    }
}

fn matches_note(found: &[&str], noun: &str) -> String {
    match found {
        [] => format!("Matches no {noun} now"),
        [one] => format!("Matches {one} now"),
        many => format!("Matches {} {noun}s now", many.len()),
    }
}

#[component]
fn Conditions(
    fields: &'static [(&'static str, &'static str, Kind)],
    conditions: Signal<Vec<Condition>>,
    selection: Signal<Selection>,
    starters: Vec<(String, Vec<Condition>)>,
    starter_label: String,
) -> Element {
    let mut conditions = conditions;
    let mut selection = selection;
    let list = conditions();
    rsx! {
        div { class: "conditions",
            div { class: "conditions-head",
                span { class: "note", "Conditions · all of them must be true" }
                select {
                    aria_label: "{starter_label}",
                    onchange: {
                        let starters = starters.clone();
                        move |event: FormEvent| {
                            if let Ok(i) = event.value().parse::<usize>()
                                && let Some((_, start)) = starters.get(i)
                            {
                                conditions.set(start.clone());
                            }
                        }
                    },
                    option { value: "", "{starter_label}" }
                    for (i, (title, _)) in starters.iter().enumerate() {
                        option { key: "{i}", value: "{i}", "{title}" }
                    }
                }
            }
            for (i, condition) in list.iter().cloned().enumerate() {
                ConditionRow {
                    key: "{i}",
                    fields,
                    condition,
                    joiner: if i == 0 { "when" } else { "and" },
                    removable: list.len() > 1,
                    onchange: move |next: Condition| conditions.write()[i] = next,
                    onremove: move |_| {
                        conditions.write().remove(i);
                    },
                }
            }
            div { class: "conditions-foot",
                button {
                    class: "button dashed small",
                    onclick: move |_| conditions.write().push(fresh(fields, fields[0].0)),
                    "+ Add condition"
                }
                span { class: "spacer" }
                label { class: "note",
                    "If several match "
                    select {
                        value: if selection() == Selection::Unique { "unique" } else { "all" },
                        onchange: move |event: FormEvent| selection.set(if event.value() == "unique" { Selection::Unique } else { Selection::All }),
                        option { value: "all", "use all of them" }
                        option { value: "unique", "use none (exactly one must match)" }
                    }
                }
            }
        }
    }
}

#[component]
fn ConditionRow(
    fields: &'static [(&'static str, &'static str, Kind)],
    condition: Condition,
    joiner: String,
    removable: bool,
    onchange: EventHandler<Condition>,
    onremove: EventHandler<()>,
) -> Element {
    let is_metadata = condition.field.starts_with("metadata.") || condition.field == METADATA;
    let selected = if is_metadata {
        METADATA.to_owned()
    } else {
        condition.field.clone()
    };
    let key = condition
        .field
        .strip_prefix("metadata.")
        .unwrap_or("")
        .to_owned();
    let kind = if is_metadata {
        Kind::Text
    } else {
        kind(fields, &condition.field)
    };
    let op = match &condition.comparison {
        Comparison::Equals(_) => "equals",
        Comparison::Regex(_) => "regex",
        Comparison::AtLeast(_) => "at_least",
        Comparison::Range(..) => "range",
        Comparison::Near(..) => "near",
    };
    let ops: &[(&str, &str)] = match kind {
        Kind::Text => &[("equals", "is"), ("regex", "matches pattern")],
        Kind::Orientation => &[("equals", "is")],
        Kind::Number => &[
            ("equals", "is"),
            ("at_least", "is at least"),
            ("range", "is between"),
            ("near", "is about"),
        ],
    };
    let (a, b) = match &condition.comparison {
        Comparison::Equals(Scalar::Text(text)) | Comparison::Regex(text) => {
            (text.clone(), String::new())
        }
        Comparison::Equals(Scalar::Number(value)) | Comparison::AtLeast(value) => {
            (number_text(*value), String::new())
        }
        Comparison::Equals(Scalar::Bool(flag)) => (flag.to_string(), String::new()),
        Comparison::Range(x, y) | Comparison::Near(x, y) => (number_text(*x), number_text(*y)),
    };
    let field = condition.field.clone();
    let with = move |op: &str, a: &str, b: &str| -> Condition {
        let number = |text: &str| text.trim().parse::<f64>().unwrap_or(0.);
        let comparison = match (kind, op) {
            (_, "regex") => Comparison::Regex(a.into()),
            (Kind::Number, "at_least") => Comparison::AtLeast(number(a)),
            (Kind::Number, "range") => Comparison::Range(number(a), number(b)),
            (Kind::Number, "near") => Comparison::Near(number(a), number(b)),
            (Kind::Number, _) => Comparison::Equals(Scalar::Number(number(a))),
            _ => Comparison::Equals(Scalar::Text(a.into())),
        };
        Condition::new(field.clone(), comparison)
    };
    rsx! {
        div { class: "condition",
            span { class: "joiner", "{joiner}" }
            select {
                aria_label: "Attribute",
                value: "{selected}",
                onchange: move |event: FormEvent| {
                    let value = event.value();
                    if value == METADATA {
                        onchange.call(Condition::new("metadata.", Comparison::Equals(Scalar::Text(String::new()))));
                    } else {
                        onchange.call(fresh(fields, &value));
                    }
                },
                for (path, title, _) in fields.iter().copied() {
                    option { key: "{path}", value: "{path}", "{title}" }
                }
                option { value: METADATA, "Other metadata…" }
            }
            if is_metadata {
                input {
                    class: "text mono narrow",
                    aria_label: "Metadata key",
                    placeholder: "macos.subrole",
                    value: "{key}",
                    onchange: {
                        let comparison = condition.comparison.clone();
                        move |event: FormEvent| onchange.call(Condition::new(format!("metadata.{}", event.value().trim()), comparison.clone()))
                    },
                }
            }
            select {
                aria_label: "Comparison",
                value: "{op}",
                onchange: {
                    let with = with.clone();
                    let (a, b) = (a.clone(), b.clone());
                    move |event: FormEvent| onchange.call(with(&event.value(), &a, &b))
                },
                for (value, title) in ops.iter().copied() {
                    option { key: "{value}", value: "{value}", "{title}" }
                }
            }
            if kind == Kind::Orientation {
                select {
                    aria_label: "Value",
                    value: "{a}",
                    onchange: {
                        let with = with.clone();
                        move |event: FormEvent| onchange.call(with("equals", &event.value(), ""))
                    },
                    for value in ["landscape", "portrait", "square"] {
                        option { key: "{value}", value: "{value}", "{value}" }
                    }
                }
            } else {
                input {
                    class: "text grow",
                    r#type: if kind == Kind::Number { "number" } else { "text" },
                    aria_label: if op == "range" { "Minimum" } else { "Value" },
                    placeholder: if op == "regex" { "regular expression, e.g. ^Huddle" } else { "" },
                    value: "{a}",
                    onchange: {
                        let with = with.clone();
                        let b = b.clone();
                        move |event: FormEvent| onchange.call(with(op, &event.value(), &b))
                    },
                }
                if op == "range" || op == "near" {
                    span { class: "note", if op == "range" { "and" } else { "±" } }
                    input {
                        class: "text grow",
                        r#type: "number",
                        aria_label: if op == "range" { "Maximum" } else { "Tolerance" },
                        value: "{b}",
                        onchange: {
                            let with = with.clone();
                            let a = a.clone();
                            move |event: FormEvent| onchange.call(with(op, &a, &event.value()))
                        },
                    }
                }
            }
            if removable {
                button { class: "round", aria_label: "Remove condition", onclick: move |_| onremove.call(()), "−" }
            }
        }
    }
}

fn display_starters() -> Vec<(String, Vec<Condition>)> {
    host()
        .displays()
        .into_iter()
        .map(|display| {
            let mut conditions = vec![Condition::new(
                "name",
                Comparison::Equals(display.name.as_str().into()),
            )];
            if let Some(paneleter_core::AttributeValue::String(orientation)) =
                display.attributes.get("orientation")
            {
                conditions.push(Condition::new(
                    "orientation",
                    Comparison::Equals(orientation.as_str().into()),
                ));
            }
            (display.name, conditions)
        })
        .collect()
}

fn window_starters() -> Vec<(String, Vec<Condition>)> {
    host()
        .windows()
        .into_iter()
        .map(|window| {
            let identifier = match window.attributes.get("application.identifier") {
                Some(paneleter_core::AttributeValue::String(id)) => Condition::new(
                    "application.identifier",
                    Comparison::Equals(id.as_str().into()),
                ),
                _ => Condition::new(
                    "application.name",
                    Comparison::Equals(window.application.as_str().into()),
                ),
            };
            (
                format!("{} — {}", window.application, window.title),
                vec![identifier],
            )
        })
        .collect()
}

#[component]
fn RuleList(
    rows: Vec<(String, String, String)>,
    editing: Option<usize>,
    onedit: EventHandler<usize>,
    onmove: EventHandler<(usize, usize)>,
    onadd: EventHandler<()>,
) -> Element {
    let count = rows.len();
    rsx! {
        div { class: "group",
            if rows.is_empty() {
                div { class: "row empty", "No rules yet." }
            }
            for (i, (name, when, then)) in rows.into_iter().enumerate() {
                div { key: "{i}", class: "row rule",
                    div { class: "order",
                        button { class: "tiny", disabled: i == 0, aria_label: "Move up", onclick: move |_| onmove.call((i, i - 1)), "▲" }
                        button { class: "tiny", disabled: i + 1 == count, aria_label: "Move down", onclick: move |_| onmove.call((i, i + 1)), "▼" }
                    }
                    div { class: "row-label",
                        span { strong { "{name}" } span { class: "muted", " · {when}" } }
                        span { class: "note", "{then}" }
                    }
                    button {
                        class: if editing == Some(i) { "button current" } else { "button" },
                        onclick: move |_| onedit.call(i),
                        "Edit"
                    }
                }
            }
            div { class: "row",
                button { class: "button dashed", onclick: move |_| onadd.call(()), "Add rule…" }
            }
        }
    }
}

#[component]
pub fn DisplayRules() -> Element {
    let store = use_context::<Store>();
    let _ = (store.tick)();
    let mut editing = use_signal(|| None::<Option<usize>>);
    let mut name = use_signal(String::new);
    let mut conditions = use_signal(Vec::<Condition>::new);
    let mut selection = use_signal(|| Selection::All);
    let mut family = use_signal(Vec::<String>::new);
    let mut switch_to = use_signal(|| None::<String>);
    let mut open = move |index: Option<usize>, rule: DisplayRule| {
        editing.set(Some(index));
        name.set(rule.name);
        conditions.set(rule.conditions);
        selection.set(rule.selection);
        family.set(rule.layouts);
        switch_to.set(rule.layout);
    };
    let doc = (store.rules)();
    let layouts_doc = (store.layouts)();
    let Ok(file) = &doc.file else {
        return rsx! { Invalid { problem: doc.file.clone().err().unwrap_or_default() } };
    };
    let rules = file.display_rules();
    let live = host().displays();
    let catalog: Vec<String> = layouts_doc
        .read(|f| f.text().parse::<paneleter_core::LayoutFile>().ok())
        .flatten()
        .map(|file| file.layouts.keys().cloned().collect())
        .unwrap_or_default();
    let rows: Vec<(String, String, String)> = rules
        .iter()
        .map(|rule| {
            let found = matched(
                live.iter().map(|d| (d.name.as_str(), &d.attributes)),
                &rule.conditions,
                rule.selection,
            );
            (
                rule.name.clone(),
                sentence(DISPLAY_FIELDS, &rule.conditions),
                format!(
                    "{} · {}",
                    if rule.layouts.is_empty() {
                        "no layouts".into()
                    } else {
                        rule.layouts.join(", ")
                    },
                    matches_note(&found, "display")
                ),
            )
        })
        .collect();
    let draft = DisplayRule {
        name: name(),
        selection: selection(),
        conditions: conditions(),
        layouts: family(),
        layout: switch_to(),
    };
    let found = matched(
        live.iter().map(|d| (d.name.as_str(), &d.attributes)),
        &draft.conditions,
        draft.selection,
    );
    let others: Vec<String> = catalog
        .iter()
        .filter(|n| !draft.layouts.contains(n))
        .cloned()
        .collect();
    let rules_for_edit = rules.clone();
    rsx! {
        div { class: "flow",
            span { class: "step", "A display connects" }
            span { class: "arrow", "→" }
            span { class: "step", "Your rules, from the top" }
            span { class: "arrow", "→" }
            span { class: "step", "None fits: the built-in rule for its shape" }
        }
        p { class: "lead", "The first rule that fits a display gives it its layouts. Window rules send windows to a display by its rule's name." }
        h2 { class: "list-title", "Your rules" }
        RuleList {
            rows,
            editing: editing().flatten(),
            onedit: move |i: usize| open(Some(i), rules_for_edit[i].clone()),
            onmove: move |(from, to): (usize, usize)| {
                store.edit(store.rules, |f| f.move_display_rule(from, to));
                editing.set(None);
            },
            onadd: move |_| open(None, DisplayRule {
                name: String::new(),
                selection: Selection::Unique,
                conditions: vec![fresh(DISPLAY_FIELDS, "name")],
                layouts: Vec::new(),
                layout: None,
            }),
        }
        if let Some(index) = editing() {
            section { class: "editor",
                label { class: "field",
                    span { class: "note", "Name" }
                    input { class: "text", value: "{name}", oninput: move |e: FormEvent| name.set(e.value()) }
                    span { class: "note", "Window rules use it to pick this display" }
                }
                Conditions {
                    fields: DISPLAY_FIELDS,
                    conditions,
                    selection,
                    starters: display_starters(),
                    starter_label: "Start from a connected display…",
                }
                div { class: "field column",
                    span { class: "note", "Layouts · the first is used when the display connects" }
                    div { class: "chips",
                        for (i, layout) in draft.layouts.iter().cloned().enumerate() {
                            span { key: "{layout}", class: if i == 0 { "chip current" } else { "chip" },
                                span { class: "index", "{i + 1}" }
                                "{layout}"
                                if i > 0 {
                                    button { class: "chip-move", aria_label: "Move {layout} earlier", onclick: move |_| family.write().swap(i, i - 1), "‹" }
                                }
                                button { class: "chip-remove", aria_label: "Remove {layout}", onclick: move |_| { family.write().remove(i); }, "×" }
                            }
                        }
                        select {
                            class: "add",
                            aria_label: "Add layout",
                            value: "",
                            onchange: move |e: FormEvent| {
                                let value = e.value();
                                if !value.is_empty() {
                                    family.write().push(value);
                                }
                            },
                            option { value: "", "Add layout…" }
                            for other in others {
                                option { key: "{other}", value: "{other}", "{other}" }
                            }
                        }
                    }
                }
                label { class: "field",
                    span { class: "note", "When rules are applied, switch to" }
                    select {
                        value: switch_to().unwrap_or_default(),
                        onchange: move |e: FormEvent| {
                            let value = e.value();
                            switch_to.set((!value.is_empty()).then_some(value));
                        },
                        option { value: "", "keep the current layout" }
                        for layout in draft.layouts.clone() {
                            option { key: "{layout}", value: "{layout}", "{layout}" }
                        }
                    }
                }
                div { class: "live-note", "● {matches_note(&found, \"connected display\")}" }
                div { class: "actions",
                    button {
                        class: "button primary",
                        disabled: draft.name.trim().is_empty() || draft.conditions.is_empty(),
                        onclick: {
                            let draft = draft.clone();
                            move |_| {
                                let mut rule = draft.clone();
                                rule.name = rule.name.trim().to_owned();
                                if rule.layout.as_ref().is_some_and(|l| !rule.layouts.contains(l)) {
                                    rule.layout = None;
                                }
                                store.edit(store.rules, |f| {
                                    if f.integer(&["version"]).is_none() {
                                        f.set(&["version"], 1);
                                    }
                                    match index {
                                        Some(i) => f.set_display_rule(i, &rule),
                                        None => f.add_display_rule(&rule),
                                    }
                                });
                                editing.set(None);
                            }
                        },
                        "Save"
                    }
                    button { class: "button", onclick: move |_| editing.set(None), "Cancel" }
                    if let Some(i) = index {
                        button {
                            class: "button danger push",
                            onclick: move |_| {
                                store.edit(store.rules, |f| f.remove_display_rule(i));
                                editing.set(None);
                            },
                            "Delete rule"
                        }
                    }
                }
            }
        }
        h2 { class: "list-title", "Built-in rules" }
        p { class: "note list-note", "Used for a display none of your rules fits. They cannot be changed; copy one into your rules and change the copy, which comes first." }
        div { class: "group",
            for shape in [DisplayShape::Portrait, DisplayShape::Wide, DisplayShape::Regular] {
                div { key: "{shape:?}", class: "row",
                    div { class: "row-label",
                        span { strong { "{built_in_title(shape)}" } span { class: "muted", " · {built_in_condition(shape)}" } }
                        span { class: "note", {shape.layouts().join(", ")} }
                    }
                    span { class: "note", "{built_in_users(shape)}" }
                    button {
                        class: "button",
                        onclick: move |_| open(None, built_in_rule(shape)),
                        "Copy to my rules"
                    }
                }
            }
        }
    }
}

#[component]
pub fn WindowRules() -> Element {
    let store = use_context::<Store>();
    let _ = (store.tick)();
    let mut editing = use_signal(|| None::<Option<usize>>);
    let mut name = use_signal(String::new);
    let mut conditions = use_signal(Vec::<Condition>::new);
    let mut selection = use_signal(|| Selection::All);
    let mut display = use_signal(String::new);
    let mut panel = use_signal(|| 1usize);
    let mut open = move |index: Option<usize>, rule: WindowRule| {
        editing.set(Some(index));
        name.set(rule.name);
        conditions.set(rule.conditions);
        selection.set(rule.selection);
        display.set(rule.display);
        panel.set(rule.panel);
    };
    let doc = (store.rules)();
    let Ok(file) = &doc.file else {
        return rsx! { Invalid { problem: doc.file.clone().err().unwrap_or_default() } };
    };
    let rules = file.window_rules();
    let display_rules = file.display_rules();
    let live_displays = host().displays();
    let live_windows = host().windows();
    let window_names: Vec<String> = live_windows
        .iter()
        .map(|w| format!("{} — {}", w.application, w.title))
        .collect();
    let resolve = |target: &str| -> Option<String> {
        let rule = display_rules.iter().find(|rule| rule.name == target)?;
        let found = matched(
            live_displays
                .iter()
                .map(|d| (d.name.as_str(), &d.attributes)),
            &rule.conditions,
            rule.selection,
        );
        match found.as_slice() {
            [one] => Some((*one).to_owned()),
            _ => None,
        }
    };
    let rows: Vec<(String, String, String)> = rules
        .iter()
        .map(|rule| {
            let found = matched(
                window_names
                    .iter()
                    .map(String::as_str)
                    .zip(live_windows.iter().map(|w| &w.attributes)),
                &rule.conditions,
                rule.selection,
            );
            let place = match resolve(&rule.display) {
                Some(shown) => format!("{} ({shown}) · panel {}", rule.display, rule.panel),
                None => format!("{} (not connected) · panel {}", rule.display, rule.panel),
            };
            (
                rule.name.clone(),
                sentence(WINDOW_FIELDS, &rule.conditions),
                format!("{place} · {}", matches_note(&found, "window")),
            )
        })
        .collect();
    let draft = WindowRule {
        name: name(),
        selection: selection(),
        conditions: conditions(),
        display: display(),
        panel: panel(),
    };
    let found = matched(
        window_names
            .iter()
            .map(String::as_str)
            .zip(live_windows.iter().map(|w| &w.attributes)),
        &draft.conditions,
        draft.selection,
    );
    let target = live_displays
        .iter()
        .find(|d| resolve(&draft.display).as_deref() == Some(d.name.as_str()))
        .cloned();
    let panel_count = (store.layouts)()
        .read(|f| f.text().parse::<paneleter_core::LayoutFile>().ok())
        .flatten()
        .zip(target.as_ref().and_then(|d| d.layout.clone()))
        .and_then(|(file, layout)| file.layouts.get(&layout).map(|l| l.panels.len()))
        .unwrap_or(6)
        .max(draft.panel);
    let rules_for_edit = rules.clone();
    let first_display = display_rules
        .first()
        .map(|r| r.name.clone())
        .unwrap_or_default();
    rsx! {
        p { class: "lead", "Send windows to the same place every time. The first rule that fits a window wins." }
        RuleList {
            rows,
            editing: editing().flatten(),
            onedit: move |i: usize| open(Some(i), rules_for_edit[i].clone()),
            onmove: move |(from, to): (usize, usize)| {
                store.edit(store.rules, |f| f.move_window_rule(from, to));
                editing.set(None);
            },
            onadd: move |_| open(None, WindowRule {
                name: String::new(),
                selection: Selection::All,
                conditions: vec![fresh(WINDOW_FIELDS, "application.name")],
                display: first_display.clone(),
                panel: 1,
            }),
        }
        if let Some(index) = editing() {
            section { class: "editor",
                label { class: "field",
                    span { class: "note", "Name" }
                    input { class: "text", value: "{name}", oninput: move |e: FormEvent| name.set(e.value()) }
                }
                Conditions {
                    fields: WINDOW_FIELDS,
                    conditions,
                    selection,
                    starters: window_starters(),
                    starter_label: "Start from an open window…",
                }
                div { class: "destination",
                    div { class: "field column grow",
                        span { class: "note", "Send to the display of rule" }
                        select {
                            value: "{display}",
                            onchange: move |e: FormEvent| display.set(e.value()),
                            for rule in display_rules.iter() {
                                option {
                                    key: "{rule.name}",
                                    value: "{rule.name}",
                                    "{rule.name} — {resolve(&rule.name).unwrap_or_else(|| \"not connected\".into())}"
                                }
                            }
                        }
                        span { class: "note", "Names come from Display rules. The rule has to pick exactly one connected display." }
                        div { class: "live-note", "● {matches_note(&found, \"open window\")}" }
                    }
                    div { class: "field column",
                        span { class: "note",
                            "Panel · "
                            {target.as_ref().map(|d| format!("{} uses {} now", d.name, d.layout.clone().unwrap_or_default())).unwrap_or_else(|| "numbers follow its layout".into())}
                        }
                        div { class: "panel-picker", role: "radiogroup", aria_label: "Panel",
                            for n in 1..=panel_count {
                                button {
                                    key: "{n}",
                                    role: "radio",
                                    aria_checked: "{n == draft.panel}",
                                    class: if n == draft.panel { "panel-cell on" } else { "panel-cell" },
                                    onclick: move |_| panel.set(n),
                                    "{n}"
                                }
                            }
                        }
                    }
                }
                div { class: "actions",
                    button {
                        class: "button primary",
                        disabled: draft.name.trim().is_empty() || draft.conditions.is_empty() || draft.display.is_empty(),
                        onclick: {
                            let draft = draft.clone();
                            move |_| {
                                let mut rule = draft.clone();
                                rule.name = rule.name.trim().to_owned();
                                store.edit(store.rules, |f| {
                                    if f.integer(&["version"]).is_none() {
                                        f.set(&["version"], 1);
                                    }
                                    match index {
                                        Some(i) => f.set_window_rule(i, &rule),
                                        None => f.add_window_rule(&rule),
                                    }
                                });
                                editing.set(None);
                            }
                        },
                        "Save"
                    }
                    button { class: "button", onclick: move |_| editing.set(None), "Cancel" }
                    if let Some(i) = index {
                        button {
                            class: "button danger push",
                            onclick: move |_| {
                                store.edit(store.rules, |f| f.remove_window_rule(i));
                                editing.set(None);
                            },
                            "Delete rule"
                        }
                    }
                }
            }
        }
        div { class: "row",
            button {
                class: "button primary",
                onclick: move |_| {
                    let outcome = host().run("rules apply");
                    let mut problem = store.problem;
                    problem.set(outcome.err());
                },
                "Apply rules now"
            }
        }
    }
}

fn built_in_title(shape: DisplayShape) -> &'static str {
    match shape {
        DisplayShape::Portrait => "Portrait displays",
        DisplayShape::Wide => "Wide displays",
        DisplayShape::Regular => "Regular displays",
    }
}

fn built_in_condition(shape: DisplayShape) -> &'static str {
    match shape {
        DisplayShape::Portrait => "taller than wide",
        DisplayShape::Wide => "at least twice as wide as tall",
        DisplayShape::Regular => "any other",
    }
}

/// Which connected displays take their layouts from the built-in rule for
/// `shape` now.
fn built_in_users(shape: DisplayShape) -> String {
    let store = use_context::<Store>();
    let rules = (store.rules)()
        .read(|f| f.display_rules())
        .unwrap_or_default();
    let live = host().displays();
    let attributes: Vec<&paneleter_core::Attributes> = live.iter().map(|d| &d.attributes).collect();
    let users: Vec<&str> = live
        .iter()
        .enumerate()
        .filter(|(i, _)| layout_source(&rules, &attributes, *i) == LayoutSource::BuiltIn(shape))
        .map(|(_, d)| d.name.as_str())
        .collect();
    if users.is_empty() {
        "No display uses it now".into()
    } else {
        format!("Used by {}", users.join(", "))
    }
}
