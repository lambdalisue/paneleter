use dioxus::prelude::*;
use paneleter_core::{AttributeValue, Attributes, DisplayShape, LayoutFile};

use super::widgets::{Invalid, NumberField, Row, Section, Switch};
use super::{Page, Store, host};
use crate::{
    Comparison, Condition, DisplayRule, LayoutSource, LiveDisplay, Selection, layout_source,
};

const EXTENT: f64 = (1u32 << 24) as f64;

/// A small drawing of a layout's panels, numbered.
#[component]
pub fn Thumbnail(panels: Vec<(f64, f64, f64, f64, String)>) -> Element {
    rsx! {
        div { class: "thumb",
            for (i, (x, y, w, h, alias)) in panels.into_iter().enumerate() {
                div {
                    key: "{i}",
                    class: "thumb-panel",
                    style: "left: {x}%; top: {y}%; width: {w}%; height: {h}%",
                    title: "{alias}",
                    "{i + 1}"
                }
            }
        }
    }
}

fn panels(file: &LayoutFile, name: &str) -> Vec<(f64, f64, f64, f64, String)> {
    file.layouts
        .get(name)
        .map(|layout| {
            layout
                .panels
                .iter()
                .map(|panel| {
                    (
                        panel.x as f64 / EXTENT * 100.,
                        panel.y as f64 / EXTENT * 100.,
                        panel.w as f64 / EXTENT * 100.,
                        panel.h as f64 / EXTENT * 100.,
                        panel.alias.clone().unwrap_or_default(),
                    )
                })
                .collect()
        })
        .unwrap_or_default()
}

#[component]
pub fn Layouts() -> Element {
    let store = use_context::<Store>();
    let mut selected = use_signal(|| None::<String>);
    let mut draft = use_signal(String::new);
    let doc = (store.layouts)();
    let Ok(file) = &doc.file else {
        return rsx! { Invalid { problem: doc.file.clone().err().unwrap_or_default() } };
    };
    let parsed: Result<LayoutFile, String> = file
        .text()
        .parse()
        .map_err(|e: paneleter_core::Error| e.to_string());
    let builtin: LayoutFile = "".parse().expect("the catalog is valid");
    let personal = file.keys(&["layouts"]);
    let current =
        selected().unwrap_or_else(|| personal.first().cloned().unwrap_or_else(|| "wide".into()));
    let shown = parsed.clone().unwrap_or_else(|_| builtin.clone());
    let mut names: Vec<String> = builtin.layouts.keys().cloned().collect();
    names.extend(personal.iter().cloned());
    let outer = file
        .integer(&["gap", "outer"])
        .or(file.integer(&["gap"]))
        .unwrap_or(20);
    let inner = file
        .integer(&["gap", "inner"])
        .or(file.integer(&["gap"]))
        .unwrap_or(16);
    let focus_cross = file
        .bool(&["navigation", "focus_cross_display"])
        .unwrap_or(true);
    let move_cross = file
        .bool(&["navigation", "move_cross_display"])
        .unwrap_or(false);
    let editable = personal.contains(&current);
    let columns = file
        .numbers(&["layouts", &current, "columns"])
        .unwrap_or_default();
    let rows = file
        .numbers(&["layouts", &current, "rows"])
        .unwrap_or_default();
    let aliases: Vec<(String, i64)> = file
        .keys(&["layouts", &current, "aliases"])
        .into_iter()
        .filter_map(|alias| {
            let number = file.integer(&["layouts", &current, "aliases", &alias])?;
            Some((alias, number))
        })
        .collect();
    rsx! {
        if let Err(problem) = &parsed {
            div { class: "banner error", "Paneleter keeps the layouts in effect: {problem}" }
        }
        div { class: "catalog",
            for name in names.clone() {
                button {
                    key: "{name}",
                    class: if name == current { "layout-card current" } else { "layout-card" },
                    onclick: {
                        let name = name.clone();
                        move |_| selected.set(Some(name.clone()))
                    },
                    Thumbnail { panels: panels(&shown, &name) }
                    span { class: "layout-name", "{name}" }
                    span { class: "note", if personal.contains(&name) { "Personal" } else { "Built in" } }
                }
            }
        }
        Section { title: "Add a layout",
            Row { label: "Name", note: "Letters, digits, - and _",
                input {
                    class: "text",
                    value: "{draft}",
                    placeholder: "work",
                    oninput: move |event: FormEvent| draft.set(event.value()),
                }
                button {
                    class: "button",
                    disabled: draft().is_empty() || names.contains(&draft()),
                    onclick: {
                        let source = current.clone();
                        let (columns, rows) = weights(&shown, &source, file);
                        move |_| {
                            let name = draft();
                            store.edit(store.layouts, |f| {
                                f.set_numbers(&["layouts", &name, "columns"], &columns);
                                f.set_numbers(&["layouts", &name, "rows"], &rows);
                            });
                            selected.set(Some(name));
                            draft.set(String::new());
                        }
                    },
                    "Add as a copy of {current}"
                }
            }
        }
        if editable {
            Section { title: "{current}",
                Row { label: "Column weights", note: "Relative widths, left to right",
                    Weights { layout: current.clone(), key_name: "columns", values: columns.clone() }
                }
                Row { label: "Row weights", note: "Relative heights, top to bottom; every column shares them",
                    Weights { layout: current.clone(), key_name: "rows", values: rows.clone() }
                }
                for number in 1..=(columns.len() * rows.len()) {
                    Row { key: "{number}", label: "Panel {number} alias",
                        input {
                            class: "text",
                            placeholder: "none",
                            value: aliases.iter().find(|(_, n)| *n == number as i64).map(|(a, _)| a.clone()).unwrap_or_default(),
                            onchange: {
                                let layout = current.clone();
                                let old: Vec<String> = aliases.iter().filter(|(_, n)| *n == number as i64).map(|(a, _)| a.clone()).collect();
                                move |event: FormEvent| {
                                    let alias = event.value().trim().to_owned();
                                    store.edit(store.layouts, |f| {
                                        for old in &old {
                                            f.remove(&["layouts", &layout, "aliases", old]);
                                        }
                                        if !alias.is_empty() {
                                            f.set(&["layouts", &layout, "aliases", &alias], number as i64);
                                        }
                                    });
                                }
                            },
                        }
                    }
                }
                div { class: "row",
                    button {
                        class: "button danger",
                        onclick: {
                            let layout = current.clone();
                            move |_| {
                                store.edit(store.layouts, |f| f.remove(&["layouts", &layout]));
                                selected.set(None);
                            }
                        },
                        "Delete {current}"
                    }
                }
            }
        } else {
            p { class: "footnote", "{current} is built in. Add a copy to change its columns, rows or aliases." }
        }
        Section { title: "Gaps",
            Row { label: "Around the edges",
                NumberField {
                    label: "Outer gap",
                    value: outer as f64,
                    onchange: move |value: f64| store.edit(store.layouts, |f| {
                        f.set(&["gap", "outer"], value.max(0.) as i64);
                        f.set(&["gap", "inner"], inner);
                    }),
                }
            }
            Row { label: "Between panels",
                NumberField {
                    label: "Inner gap",
                    value: inner as f64,
                    onchange: move |value: f64| store.edit(store.layouts, |f| {
                        f.set(&["gap", "outer"], outer);
                        f.set(&["gap", "inner"], value.max(0.) as i64);
                    }),
                }
            }
        }
        Section { title: "Across displays",
            Row { label: "Focus continues to the next display",
                Switch {
                    label: "Focus continues to the next display",
                    on: focus_cross,
                    onchange: move |on: bool| store.edit(store.layouts, |f| f.set(&["navigation", "focus_cross_display"], on)),
                }
            }
            Row { label: "Move and swap continue to the next display",
                Switch {
                    label: "Move and swap continue to the next display",
                    on: move_cross,
                    onchange: move |on: bool| store.edit(store.layouts, |f| f.set(&["navigation", "move_cross_display"], on)),
                }
            }
        }
    }
}

/// The weights of a layout to copy: written ones for a personal layout, and
/// for a built-in one those its panels show.
fn weights(shown: &LayoutFile, name: &str, file: &crate::TomlFile) -> (Vec<f64>, Vec<f64>) {
    if let (Some(columns), Some(rows)) = (
        file.numbers(&["layouts", name, "columns"]),
        file.numbers(&["layouts", name, "rows"]),
    ) {
        return (columns, rows);
    }
    let Some(layout) = shown.layouts.get(name) else {
        return (vec![1.], vec![1.]);
    };
    let mut columns: Vec<(u32, u32)> = layout.panels.iter().map(|p| (p.x, p.w)).collect();
    columns.sort_unstable();
    columns.dedup();
    let mut rows: Vec<(u32, u32)> = layout.panels.iter().map(|p| (p.y, p.h)).collect();
    rows.sort_unstable();
    rows.dedup();
    let smallest =
        |sizes: &[(u32, u32)]| sizes.iter().map(|(_, s)| *s).min().unwrap_or(1).max(1) as f64;
    let scale = |sizes: &[(u32, u32)]| {
        let unit = smallest(sizes);
        sizes
            .iter()
            .map(|(_, s)| (*s as f64 / unit * 10.).round() / 10.)
            .collect()
    };
    (scale(&columns), scale(&rows))
}

#[component]
fn Weights(layout: String, key_name: String, values: Vec<f64>) -> Element {
    let store = use_context::<Store>();
    rsx! {
        div { class: "weights",
            for (i, value) in values.iter().copied().enumerate() {
                NumberField {
                    key: "{i}",
                    label: "Weight {i + 1}",
                    value,
                    min: 0.1,
                    step: 0.5,
                    onchange: {
                        let layout = layout.clone();
                        let key_name = key_name.clone();
                        let values = values.clone();
                        move |weight: f64| {
                            let mut values = values.clone();
                            values[i] = weight.max(0.1);
                            store.edit(store.layouts, |f| f.set_numbers(&["layouts", &layout, &key_name], &values));
                        }
                    },
                }
            }
            button {
                class: "button small",
                aria_label: "Add one",
                onclick: {
                    let layout = layout.clone();
                    let key_name = key_name.clone();
                    let values = values.clone();
                    move |_| {
                        let mut values = values.clone();
                        values.push(1.);
                        store.edit(store.layouts, |f| f.set_numbers(&["layouts", &layout, &key_name], &values));
                    }
                },
                "+"
            }
            if values.len() > 1 {
                button {
                    class: "button small",
                    aria_label: "Remove the last",
                    onclick: {
                        let layout = layout.clone();
                        let key_name = key_name.clone();
                        let values = values.clone();
                        move |_| {
                            let mut values = values.clone();
                            values.pop();
                            store.edit(store.layouts, |f| f.set_numbers(&["layouts", &layout, &key_name], &values));
                        }
                    },
                    "−"
                }
            }
        }
    }
}

/// The name a display's own rule gets when it is chosen on the Displays
/// page.
fn own_rule(display: &str) -> String {
    let slug: String = display
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    format!("display-{}", slug.trim_matches('-'))
}

#[component]
pub fn Displays() -> Element {
    let store = use_context::<Store>();
    let mut page = use_context::<Signal<Page>>();
    let _ = (store.tick)();
    let displays = host().displays();
    let rules_doc = (store.rules)();
    let layouts_doc = (store.layouts)();
    let mut picked = use_signal(|| 0usize);
    let index = picked().min(displays.len().saturating_sub(1));
    let Some(display) = displays.get(index).cloned() else {
        return rsx! { p { class: "footnote", "No display is connected." } };
    };
    let shown: LayoutFile = layouts_doc
        .read(|f| f.text().parse::<LayoutFile>().ok())
        .flatten()
        .unwrap_or_else(|| "".parse().expect("the catalog is valid"));
    let rules = rules_doc.read(|f| f.display_rules()).unwrap_or_default();
    let attributes: Vec<&Attributes> = displays.iter().map(|d| &d.attributes).collect();
    let source = layout_source(&rules, &attributes, index);
    let name = own_rule(&display.name);
    let own = rules.iter().position(|rule| rule.name == name);
    let family = display.family.clone();
    let others: Vec<String> = shown
        .layouts
        .keys()
        .filter(|n| !family.contains(n))
        .cloned()
        .collect();
    let nothing_to_add = others.is_empty();
    let write = {
        let shown = display.name.clone();
        move |family: Vec<String>| {
            let rule = DisplayRule {
                name: name.clone(),
                selection: Selection::Unique,
                conditions: vec![Condition::new(
                    "name",
                    Comparison::Equals(shown.as_str().into()),
                )],
                layouts: family,
                layout: None,
            };
            store.edit(store.rules, |f| match own {
                Some(index) => f.set_display_rule(index, &rule),
                None => {
                    if f.integer(&["version"]).is_none() {
                        f.set(&["version"], 1);
                    }
                    f.add_display_rule(&rule);
                    let last = f.display_rules().len() - 1;
                    f.move_display_rule(last, 0);
                }
            });
        }
    };
    let screens = arrangement(&displays);
    let (decided, explained) = match source {
        LayoutSource::Rule(i) if Some(i) == own => (
            "This display's own rule".to_owned(),
            "Chosen here for this display. Its rule comes first, so no other rule changes it.",
        ),
        LayoutSource::Rule(i) => (
            format!("Your rule {}", rules[i].name),
            "The first of your display rules that fits this display.",
        ),
        LayoutSource::BuiltIn(shape) => (
            format!("Built-in rule for {}", shape_name(shape)),
            "None of your display rules fits this display, so the built-in rule for its shape is used.",
        ),
        LayoutSource::Nothing => (
            "Nothing".to_owned(),
            "Its size is unknown, so no built-in rule fits.",
        ),
    };
    rsx! {
        div { class: "stage", role: "listbox", aria_label: "Connected displays",
            div { class: "stage-area",
            for (i, (live, (x, y, w, h))) in displays.iter().zip(screens).enumerate() {
                button {
                    key: "{i}",
                    class: if i == index { "display current" } else { "display" },
                    style: "left: {x}%; top: {y}%; width: {w}%; height: {h}%",
                    role: "option",
                    aria_selected: "{i == index}",
                    title: "{live.name}",
                    onclick: move |_| picked.set(i),
                    div { class: "bezel",
                        for (j, (px, py, pw, ph, _)) in live.layout.as_deref().map(|l| panels(&shown, l)).unwrap_or_default().into_iter().enumerate() {
                            div {
                                key: "{j}",
                                class: "screen-panel",
                                style: "left: {px}%; top: {py}%; width: {pw}%; height: {ph}%",
                            }
                        }
                    }
                    span { class: "display-name", "{live.name}" }
                }
            }
            }
        }
        Section { title: "{display.name}",
            Row { label: "Layouts come from", note: "{explained}",
                if matches!(source, LayoutSource::BuiltIn(_)) {
                    span { class: "badge", "Built in" }
                }
                span { "{decided}" }
                if matches!(source, LayoutSource::Rule(i) if Some(i) != own) {
                    button { class: "link", onclick: move |_| page.set(Page::DisplayRules), "Open Display rules" }
                }
            }
            div { class: "layout-strip",
                for (i, layout) in family.iter().enumerate() {
                    div {
                        key: "{layout}",
                        class: if Some(layout) == display.layout.as_ref() { "layout-card current" } else { "layout-card" },
                        Thumbnail { panels: panels(&shown, layout) }
                        span { class: "layout-name", "{layout}" }
                        span { class: "note",
                            if Some(layout) == display.layout.as_ref() { "In use" } else if i == 0 { "First" } else { "{i + 1}" }
                        }
                        if own.is_some() && family.len() > 1 {
                            div { class: "actions",
                                if i > 0 {
                                    button {
                                        class: "button small",
                                        aria_label: "Move {layout} earlier",
                                        onclick: {
                                            let write = write.clone();
                                            let family = family.clone();
                                            move |_| {
                                                let mut next = family.clone();
                                                next.swap(i, i - 1);
                                                write(next);
                                            }
                                        },
                                        "‹"
                                    }
                                }
                                button {
                                    class: "button small danger",
                                    aria_label: "Remove {layout}",
                                    onclick: {
                                        let write = write.clone();
                                        let family = family.clone();
                                        move |_| write(family.iter().filter(|n| *n != &family[i]).cloned().collect())
                                    },
                                    "Remove"
                                }
                            }
                        }
                    }
                }
            }
            if let Some(index) = own {
                Row { label: "Add a layout", note: "The first one is used when this display connects; layout next cycles through them in this order.",
                    select {
                        aria_label: "Add layout",
                        value: "",
                        disabled: nothing_to_add,
                        onchange: {
                            let write = write.clone();
                            let family = family.clone();
                            move |event: FormEvent| {
                                let value = event.value();
                                if !value.is_empty() {
                                    let mut next = family.clone();
                                    next.push(value);
                                    write(next);
                                }
                            }
                        },
                        option { value: "", "Choose…" }
                        for other in others {
                            option { key: "{other}", value: "{other}", "{other}" }
                        }
                    }
                }
                Row { label: "Stop choosing for this display", note: "Removes its own rule; the next rule that fits decides again.",
                    button {
                        class: "button",
                        onclick: move |_| store.edit(store.rules, |f| f.remove_display_rule(index)),
                        "Use the rules"
                    }
                }
            } else {
                Row { label: "Choose layouts for this display", note: "Adds a display rule for it alone, starting from these layouts.",
                    button {
                        class: "button",
                        onclick: {
                            let write = write.clone();
                            let family = family.clone();
                            move |_| write(family.clone())
                        },
                        "Customize…"
                    }
                }
            }
        }
    }
}

/// Where each display sits in a drawing of them all, as percentages of a
/// box that keeps their arrangement and proportions.
fn arrangement(displays: &[LiveDisplay]) -> Vec<(f64, f64, f64, f64)> {
    let number = |d: &LiveDisplay, key: &str| match d.attributes.get(key) {
        Some(AttributeValue::Number(value)) => *value,
        _ => 0.,
    };
    let frames: Vec<(f64, f64, f64, f64)> = displays
        .iter()
        .map(|d| {
            (
                number(d, "position.x"),
                number(d, "position.y"),
                number(d, "size.width").max(1.),
                number(d, "size.height").max(1.),
            )
        })
        .collect();
    let left = frames.iter().map(|f| f.0).fold(f64::INFINITY, f64::min);
    let top = frames.iter().map(|f| f.1).fold(f64::INFINITY, f64::min);
    let right = frames
        .iter()
        .map(|f| f.0 + f.2)
        .fold(f64::NEG_INFINITY, f64::max);
    let bottom = frames
        .iter()
        .map(|f| f.1 + f.3)
        .fold(f64::NEG_INFINITY, f64::max);
    // The stage is STAGE_RATIO times as wide as tall; the arrangement is
    // scaled to fit it and centred.
    let (width, height) = (right - left, bottom - top);
    let scale = (STAGE_RATIO / width).min(1. / height);
    let (dx, dy) = (
        (STAGE_RATIO - width * scale) / 2.,
        (1. - height * scale) / 2.,
    );
    frames
        .into_iter()
        .map(|(x, y, w, h)| {
            (
                ((x - left) * scale + dx) / STAGE_RATIO * 100.,
                ((y - top) * scale + dy) * 100.,
                w * scale / STAGE_RATIO * 100.,
                h * scale * 100.,
            )
        })
        .collect()
}

/// The width of the drawing of the displays over its height, as the CSS
/// gives its inner box.
const STAGE_RATIO: f64 = 3.;

fn shape_name(shape: DisplayShape) -> &'static str {
    match shape {
        DisplayShape::Portrait => "portrait displays",
        DisplayShape::Wide => "wide displays",
        DisplayShape::Regular => "regular displays",
    }
}
