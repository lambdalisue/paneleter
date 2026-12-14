use dioxus::prelude::*;

use super::widgets::{Invalid, NumberField, Row, Section, Switch};
use super::{Page, Store, host};
use crate::shown;

#[component]
pub fn General() -> Element {
    let store = use_context::<Store>();
    let mut page = use_context::<Signal<Page>>();
    let _ = (store.tick)();
    let host = host();
    let mut login_problem = use_signal(|| None::<String>);
    let opens = host.opens_at_login();
    let trusted = host.accessibility();
    let config = (store.config)();
    if let Err(problem) = &config.file {
        return rsx! { Invalid { problem: problem.clone() } };
    }
    let indicators = config
        .read(|f| f.bool(&["indicators"]))
        .flatten()
        .unwrap_or(true);
    let restore = config
        .read(|f| f.string(&["restore"]))
        .flatten()
        .unwrap_or_else(|| "latest".into());
    let autosave = config
        .read(|f| f.integer(&["autosave_seconds"]))
        .flatten()
        .unwrap_or(2);
    let apply_rules = config
        .read(|f| f.bool(&["apply_rules"]))
        .flatten()
        .unwrap_or(false);
    let activation = config
        .read(|f| f.string(&["activation_key"]))
        .flatten()
        .unwrap_or_else(|| "alt".into());
    let (_, symbols) = shown(&format!("{activation}-x"));
    let symbols = symbols.trim_end_matches('X').to_owned();
    let snapshots = snapshot_names();
    rsx! {
        Section { title: "Paneleter",
            Row { label: "Open at login", note: "Listed under Login Items in System Settings",
                Switch {
                    label: "Open at login",
                    on: opens,
                    onchange: move |open: bool| {
                        login_problem.set(host.set_opens_at_login(open).err());
                        let mut tick = store.tick;
                        *tick.write() += 1;
                    },
                }
            }
            if let Some(problem) = login_problem() {
                div { class: "row-problem", "{problem}" }
            }
            Row {
                label: "Accessibility permission",
                note: "Needed to move and resize other applications' windows",
                if trusted {
                    span { class: "ok", "Granted" }
                } else {
                    span { class: "warn", "Not granted" }
                }
                button {
                    class: "button",
                    onclick: move |_| super::host().open_accessibility_settings(),
                    "Open Privacy Settings…"
                }
            }
        }
        Section { title: "Interaction",
            Row {
                label: "Activation key",
                note: "Hold it to see panels and drag windows into them. Shortcuts are built on it.",
                span { class: "chip accent", "{symbols}" }
                button { class: "link", onclick: move |_| page.set(Page::Hotkeys), "Change in Hotkeys" }
            }
            Row {
                label: "Placement indicators",
                note: "Window outlines and the brief panel number after a placement",
                Switch {
                    label: "Placement indicators",
                    on: indicators,
                    onchange: move |on: bool| store.edit(store.config, |f| f.set(&["indicators"], on)),
                }
            }
        }
        Section { title: "When Paneleter opens",
            Row { label: "Restore placements from", note: "Puts windows that are still open back where they were",
                select {
                    value: "{restore}",
                    onchange: move |event: FormEvent| {
                        let value = event.value();
                        store.edit(store.config, |f| f.set(&["restore"], value.as_str()));
                    },
                    option { value: "latest", "Latest snapshot" }
                    option { value: "none", "Don't restore" }
                    for name in snapshots {
                        option { value: "{name}", "{name}" }
                    }
                }
            }
            Row { label: "Save the latest snapshot every", note: "0 turns periodic saving off",
                NumberField {
                    label: "Seconds between saves",
                    value: autosave as f64,
                    onchange: move |seconds: f64| {
                        let seconds = seconds.clamp(0., 86400.) as i64;
                        store.edit(store.config, |f| f.set(&["autosave_seconds"], seconds));
                    },
                }
                span { class: "note", "seconds" }
            }
            Row { label: "Apply window rules", note: "Runs your window rules after restoring. Display rules always apply.",
                Switch {
                    label: "Apply window rules when Paneleter opens",
                    on: apply_rules,
                    onchange: move |on: bool| store.edit(store.config, |f| f.set(&["apply_rules"], on)),
                }
            }
        }
        p { class: "footnote",
            "Saved to {config.path.display()} and applied at once · "
            button { class: "link", onclick: move |_| super::host().reveal(&config.path), "Reveal in Finder" }
        }
    }
}

fn snapshot_names() -> Vec<String> {
    let directory = host().paths().snapshots;
    let mut names: Vec<String> = std::fs::read_dir(directory)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            let name = name.strip_suffix(".json")?;
            (name != "latest").then(|| name.to_owned())
        })
        .collect();
    names.sort();
    names
}

const BORDER_COLORS: [(&str, &str, &str); 3] = [
    ("focused_color", "Focused", "#00A6FF"),
    ("unfocused_color", "Unfocused", "#FF9E14"),
    ("contrast_color", "Contrast edge", "#080D14"),
];

const BORDER_WIDTHS: [(&str, &str, f64); 3] = [
    ("focused_width", "Focused width", 6.),
    ("unfocused_width", "Unfocused width", 4.),
    ("contrast_width", "Contrast width", 1.),
];

#[component]
pub fn Borders() -> Element {
    let store = use_context::<Store>();
    let config = (store.config)();
    if let Err(problem) = &config.file {
        return rsx! { Invalid { problem: problem.clone() } };
    }
    let enabled = config
        .read(|f| f.bool(&["borders", "enabled"]))
        .flatten()
        .unwrap_or(true);
    let opacity = config
        .read(|f| f.float(&["borders", "opacity"]))
        .flatten()
        .unwrap_or(1.);
    let offset = config
        .read(|f| f.float(&["borders", "offset"]))
        .flatten()
        .unwrap_or(0.);
    rsx! {
        Section { title: "Placement borders",
            Row { label: "Show borders", note: "Outlines around placed windows",
                Switch {
                    label: "Show borders",
                    on: enabled,
                    onchange: move |on: bool| store.edit(store.config, |f| f.set(&["borders", "enabled"], on)),
                }
            }
            for (key, label, fallback) in BORDER_COLORS {
                Row { key: "{key}", label: "{label} color",
                    input {
                        r#type: "color",
                        aria_label: "{label} color",
                        value: config.read(|f| f.string(&["borders", key])).flatten().unwrap_or_else(|| fallback.into()),
                        onchange: move |event: FormEvent| {
                            let value = event.value().to_uppercase();
                            store.edit(store.config, |f| f.set(&["borders", key], value.as_str()));
                        },
                    }
                }
            }
            for (key, label, fallback) in BORDER_WIDTHS {
                Row { key: "{key}", label: "{label}",
                    NumberField {
                        label: "{label}",
                        value: config.read(|f| f.float(&["borders", key])).flatten().unwrap_or(fallback),
                        step: 0.5,
                        onchange: move |value: f64| store.edit(store.config, |f| f.set(&["borders", key], value)),
                    }
                }
            }
            Row { label: "Opacity",
                input {
                    r#type: "range",
                    aria_label: "Opacity",
                    min: "0",
                    max: "1",
                    step: "0.05",
                    value: "{opacity}",
                    onchange: move |event: FormEvent| {
                        if let Ok(value) = event.value().parse::<f64>() {
                            store.edit(store.config, |f| f.set(&["borders", "opacity"], value));
                        }
                    },
                }
            }
            Row { label: "Offset", note: "Distance from the window edge",
                NumberField {
                    label: "Offset",
                    value: offset,
                    min: -20.,
                    step: 0.5,
                    onchange: move |value: f64| store.edit(store.config, |f| f.set(&["borders", "offset"], value)),
                }
            }
        }
    }
}

#[component]
pub fn Snapshots() -> Element {
    let store = use_context::<Store>();
    let _ = (store.tick)();
    let mut draft = use_signal(String::new);
    let mut problem = use_signal(|| None::<String>);
    let names = snapshot_names();
    let mut run = move |command: String| {
        problem.set(host().run(&command).err());
        let mut tick = store.tick;
        *tick.write() += 1;
    };
    rsx! {
        Section { title: "Save the current arrangement",
            Row { label: "Name", note: "Letters, digits, - and _",
                input {
                    class: "text",
                    placeholder: "work",
                    value: "{draft}",
                    oninput: move |event: FormEvent| draft.set(event.value()),
                }
                button {
                    class: "button primary",
                    disabled: draft().is_empty(),
                    onclick: move |_| {
                        run(format!("snapshot save {}", draft()));
                        draft.set(String::new());
                    },
                    "Save"
                }
            }
        }
        if let Some(problem) = problem() {
            div { class: "banner error", "{problem}" }
        }
        Section { title: "Saved snapshots",
            if names.is_empty() {
                div { class: "row empty", "No named snapshots yet." }
            }
            for name in names {
                Row { key: "{name}", label: "{name}",
                    button {
                        class: "button",
                        onclick: {
                            let name = name.clone();
                            move |_| run(format!("snapshot restore {name}"))
                        },
                        "Restore"
                    }
                    button {
                        class: "button danger",
                        onclick: {
                            let name = name.clone();
                            move |_| {
                                let path = host().paths().snapshots.join(format!("{name}.json"));
                                problem.set(std::fs::remove_file(&path).err().map(|e| format!("{}: {e}", path.display())));
                                let mut tick = store.tick;
                                *tick.write() += 1;
                            }
                        },
                        "Delete"
                    }
                }
            }
        }
    }
}
