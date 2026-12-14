use dioxus::prelude::*;

#[component]
pub fn Switch(label: String, on: bool, onchange: EventHandler<bool>) -> Element {
    rsx! {
        button {
            class: if on { "switch on" } else { "switch" },
            role: "switch",
            aria_label: "{label}",
            aria_checked: "{on}",
            onclick: move |_| onchange.call(!on),
            span { class: "knob" }
        }
    }
}

#[component]
pub fn Section(title: String, children: Element) -> Element {
    rsx! {
        section { class: "section",
            h2 { "{title}" }
            div { class: "group", {children} }
        }
    }
}

/// A row of a group: a label with an optional note on the left, the
/// controls on the right.
#[component]
pub fn Row(label: String, #[props(default)] note: String, children: Element) -> Element {
    rsx! {
        div { class: "row",
            div { class: "row-label",
                span { "{label}" }
                if !note.is_empty() {
                    span { class: "note", "{note}" }
                }
            }
            div { class: "row-controls", {children} }
        }
    }
}

#[component]
pub fn NumberField(
    label: String,
    value: f64,
    #[props(default = 0.)] min: f64,
    #[props(default = 1.)] step: f64,
    onchange: EventHandler<f64>,
) -> Element {
    rsx! {
        input {
            class: "number",
            r#type: "number",
            aria_label: "{label}",
            min: "{min}",
            step: "{step}",
            value: "{value}",
            onchange: move |event: FormEvent| {
                if let Ok(value) = event.value().parse::<f64>() {
                    onchange.call(value);
                }
            },
        }
    }
}

/// A notice that a file cannot be edited until it is valid again.
#[component]
pub fn Invalid(problem: String) -> Element {
    rsx! {
        div { class: "banner error",
            "{problem}"
            div { class: "note", "Fix the file by hand; the window leaves it alone until it is valid." }
        }
    }
}
