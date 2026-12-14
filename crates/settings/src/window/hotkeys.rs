use dioxus::prelude::*;

use super::widgets::{Invalid, Row, Section};
use super::{Store, host};
use crate::{Held, record, shown};

const GROUPS: &[(&str, &[(&str, &str)])] = &[
    (
        "Focus",
        &[
            ("Focus left", "focus left"),
            ("Focus down", "focus down"),
            ("Focus up", "focus up"),
            ("Focus right", "focus right"),
            ("Next window in the panel", "focus stack next"),
            ("Previous window in the panel", "focus stack previous"),
        ],
    ),
    (
        "Move",
        &[
            ("Move left", "move left"),
            ("Move down", "move down"),
            ("Move up", "move up"),
            ("Move right", "move right"),
        ],
    ),
    (
        "Swap",
        &[
            ("Swap left", "swap left"),
            ("Swap down", "swap down"),
            ("Swap up", "swap up"),
            ("Swap right", "swap right"),
        ],
    ),
    (
        "Displays",
        &[
            ("Focus the display on the left", "focus display left"),
            ("Focus the display below", "focus display down"),
            ("Focus the display above", "focus display up"),
            ("Focus the display on the right", "focus display right"),
            ("Move to the display on the left", "move display left"),
            ("Move to the display below", "move display down"),
            ("Move to the display above", "move display up"),
            ("Move to the display on the right", "move display right"),
        ],
    ),
    (
        "Window and layout",
        &[
            ("Place or release the window", "toggle"),
            ("Next layout", "layout next"),
        ],
    ),
];

const PANELS: [&str; 12] = [
    "1", "2", "3", "4", "5", "6", "insert", "home", "pageup", "delete", "end", "pagedown",
];

const MODIFIERS: [(&str, &str, &str); 4] = [
    ("ctrl", "⌃", "Control"),
    ("alt", "⌥", "Option"),
    ("shift", "⇧", "Shift"),
    ("cmd", "⌘", "Command"),
];

fn canonical(name: &str) -> &str {
    match name {
        "opt" => "alt",
        "super" => "cmd",
        other => other,
    }
}

#[component]
pub fn Hotkeys() -> Element {
    let store = use_context::<Store>();
    let config = (store.config)();
    let hotkeys = (store.hotkeys)();
    if let Err(problem) = config.file.as_ref().and(hotkeys.file.as_ref()) {
        return rsx! { Invalid { problem: problem.clone() } };
    }
    let activation = config
        .read(|f| f.string(&["activation_key"]))
        .flatten()
        .unwrap_or_else(|| "alt".into());
    let held: Vec<String> = activation
        .split('-')
        .map(|n| canonical(n).to_owned())
        .collect();
    let bindings = hotkeys.read(|f| f.bindings()).unwrap_or_default();
    let known: Vec<String> = GROUPS
        .iter()
        .flat_map(|(_, rows)| rows.iter().map(|(_, command)| (*command).to_owned()))
        .chain(PANELS.iter().flat_map(|panel| {
            [
                format!("focus panel {panel}"),
                format!("place {panel}"),
                format!("swap panel {panel}"),
            ]
        }))
        .collect();
    let mut others: Vec<String> = bindings
        .iter()
        .map(|binding| binding.command.clone())
        .filter(|command| !known.contains(command))
        .collect();
    others.dedup();
    rsx! {
        Section { title: "Activation key",
            Row {
                label: "Hold to show panels",
                note: "One modifier or several together. Shortcuts written with mod use it.",
                div { class: "segmented", role: "group", aria_label: "Activation key",
                    for (name, symbol, title) in MODIFIERS {
                        button {
                            key: "{name}",
                            class: if held.iter().any(|h| h == name) { "seg on" } else { "seg" },
                            title: "{title}",
                            aria_pressed: "{held.iter().any(|h| h == name)}",
                            onclick: {
                                let held = held.clone();
                                move |_| {
                                    let mut next: Vec<&str> = MODIFIERS
                                        .iter()
                                        .map(|(n, _, _)| *n)
                                        .filter(|n| (*n == name) != held.iter().any(|h| h == n))
                                        .collect();
                                    next.retain(|n| !n.is_empty());
                                    if next.is_empty() || next == ["shift"] {
                                        return;
                                    }
                                    let value = next.join("-");
                                    store.edit(store.config, |f| f.set(&["activation_key"], value.as_str()));
                                }
                            },
                            "{symbol} {title}"
                        }
                    }
                }
            }
        }
        for (title, rows) in GROUPS.iter().copied() {
            Section { key: "{title}", title: "{title}",
                for (label, command) in rows.iter().copied() {
                    Shortcut {
                        key: "{command}",
                        label: "{label}",
                        command: "{command}",
                        hotkey: first(&bindings, command),
                        activation: activation.clone(),
                    }
                }
            }
        }
        Section { title: "Panels",
            for panel in PANELS {
                for (verb, command) in [
                    ("Focus panel", format!("focus panel {panel}")),
                    ("Send to panel", format!("place {panel}")),
                    ("Swap with panel", format!("swap panel {panel}")),
                ] {
                    Shortcut {
                        key: "{command}",
                        label: "{verb} {panel}",
                        command: command.clone(),
                        hotkey: first(&bindings, &command),
                        activation: activation.clone(),
                    }
                }
            }
        }
        if !others.is_empty() {
            Section { title: "Other commands",
                for command in others {
                    Shortcut {
                        key: "{command}",
                        label: "{command}",
                        command: command.clone(),
                        hotkey: first(&bindings, &command),
                        activation: activation.clone(),
                    }
                }
            }
        }
    }
}

fn first(bindings: &[crate::Binding], command: &str) -> Option<String> {
    bindings
        .iter()
        .find(|binding| binding.command == command)
        .map(|binding| binding.hotkey.clone())
}

#[component]
fn Shortcut(label: String, command: String, hotkey: Option<String>, activation: String) -> Element {
    let store = use_context::<Store>();
    let mut recording = use_signal(|| false);
    let mut problem = use_signal(|| None::<String>);
    let mut stop = move || {
        recording.set(false);
        host().record_hotkeys(false);
    };
    let symbols: String = activation
        .split('-')
        .map(|name| match canonical(name) {
            "ctrl" => "⌃",
            "alt" => "⌥",
            "shift" => "⇧",
            _ => "⌘",
        })
        .collect();
    rsx! {
        Row { label: "{label}",
            if let Some(problem) = problem() {
                span { class: "warn small", "{problem}" }
            }
            button {
                class: if recording() { "recorder recording" } else { "recorder" },
                aria_label: "Shortcut for {label}",
                onclick: move |_| {
                    problem.set(None);
                    recording.set(true);
                    host().record_hotkeys(true);
                },
                onblur: move |_| {
                    if recording() {
                        stop();
                    }
                },
                onkeydown: {
                    let command = command.clone();
                    let activation = activation.clone();
                    move |event: KeyboardEvent| {
                        if !recording() {
                            return;
                        }
                        event.prevent_default();
                        let code = event.code().to_string();
                        if code == "Escape" {
                            stop();
                            return;
                        }
                        let modifiers = event.modifiers();
                        let held = Held {
                            ctrl: modifiers.ctrl(),
                            alt: modifiers.alt(),
                            shift: modifiers.shift(),
                            cmd: modifiers.meta(),
                        };
                        if code.starts_with("Alt") || code.starts_with("Control")
                            || code.starts_with("Shift") || code.starts_with("Meta")
                        {
                            return;
                        }
                        match record(&code, held, &activation) {
                            Ok(hotkey) => {
                                store.edit(store.hotkeys, |f| f.bind(&command, Some(&hotkey)));
                                stop();
                            }
                            Err(message) => problem.set(Some(message)),
                        }
                    }
                },
                if recording() {
                    span { class: "hint", "Hold {symbols} and press a key…" }
                } else if let Some(hotkey) = &hotkey {
                    {
                        let (uses, rest) = shown(hotkey);
                        rsx! {
                            if uses {
                                span { class: "chip accent", "{symbols}" }
                            }
                            span { class: "keys", "{rest}" }
                        }
                    }
                } else {
                    span { class: "hint", "Click to record" }
                }
            }
            if hotkey.is_some() {
                button {
                    class: "clear",
                    aria_label: "Clear the shortcut for {label}",
                    onclick: {
                        let command = command.clone();
                        move |_| store.edit(store.hotkeys, |f| f.bind(&command, None))
                    },
                    "×"
                }
            }
        }
    }
}
