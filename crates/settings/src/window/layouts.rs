use dioxus::prelude::*;
use paneleter_core::LayoutFile;

use super::widgets::{Invalid, NumberField, Row, Section, Switch};
use super::{Page, Store, host};
use crate::{Comparison, Condition, DisplayRule, Selection};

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
    let Some(display) = displays
        .get(picked().min(displays.len().saturating_sub(1)))
        .cloned()
    else {
        return rsx! { p { class: "footnote", "No display is connected." } };
    };
    let name = own_rule(&display.name);
    let rules = rules_doc.read(|f| f.display_rules()).unwrap_or_default();
    let own = rules.iter().position(|rule| rule.name == name);
    let catalog: Vec<String> = layouts_doc
        .read(|f| f.text().parse::<LayoutFile>().ok())
        .flatten()
        .map(|file| file.layouts.keys().cloned().collect())
        .unwrap_or_default();
    let family = display.family.clone();
    let others: Vec<String> = catalog
        .iter()
        .filter(|n| !family.contains(n))
        .cloned()
        .collect();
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
    rsx! {
        div { class: "arrangement", role: "listbox", aria_label: "Connected displays",
            for (i, live) in displays.iter().enumerate() {
                button {
                    key: "{i}",
                    class: if i == picked() { "screen current" } else { "screen" },
                    role: "option",
                    aria_selected: "{i == picked()}",
                    onclick: move |_| picked.set(i),
                    strong { "{live.name}" }
                    span { "using {live.layout.clone().unwrap_or_else(|| \"no layout\".into())}" }
                }
            }
        }
        Section { title: "Layouts for {display.name}",
            div { class: "row",
                div { class: "segmented",
                    button {
                        class: if own.is_none() { "seg on" } else { "seg" },
                        onclick: move |_| {
                            if let Some(index) = own {
                                store.edit(store.rules, |f| f.remove_display_rule(index));
                            }
                        },
                        "Default for its shape"
                    }
                    button {
                        class: if own.is_some() { "seg on" } else { "seg" },
                        onclick: {
                            let write = write.clone();
                            let family = family.clone();
                            move |_| if own.is_none() { write(family.clone()) }
                        },
                        "Choose for this display"
                    }
                }
            }
            div { class: "row chips",
                for (i, layout) in family.iter().enumerate() {
                    span {
                        key: "{layout}",
                        class: if Some(layout) == display.layout.as_ref() { "chip current" } else { "chip" },
                        span { class: "index", "{i + 1}" }
                        "{layout}"
                        if own.is_some() && family.len() > 1 {
                            button {
                                class: "chip-remove",
                                aria_label: "Remove {layout}",
                                onclick: {
                                    let write = write.clone();
                                    let family = family.clone();
                                    move |_| write(family.iter().filter(|n| *n != &family[i]).cloned().collect())
                                },
                                "×"
                            }
                        }
                    }
                }
                if own.is_some() && !others.is_empty() {
                    select {
                        class: "add",
                        aria_label: "Add layout",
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
                        option { value: "", "Add layout…" }
                        for other in others {
                            option { key: "{other}", value: "{other}", "{other}" }
                        }
                    }
                }
            }
            p { class: "note pad",
                if own.is_some() {
                    "The first is used when this display connects; layout next cycles through them. Saved as the display rule {own_rule(&display.name)}."
                } else {
                    "Follows the first display rule that fits, or the default for its shape."
                }
            }
        }
        div { class: "banner",
            "The choices here are display rules. Add conditions, reorder them, or name them for window rules under Display rules. "
            button { class: "link", onclick: move |_| page.set(Page::DisplayRules), "Open Display rules" }
        }
    }
}
