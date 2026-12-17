use std::ffi::OsStr;
use std::path::Path;

use dioxus::prelude::*;

use super::host;
use super::icons::{self, Icon};
use super::widgets::{Row, Section};

const REPOSITORY: &str = "https://github.com/lambdalisue/paneleter";

#[component]
pub fn About() -> Element {
    let paths = host().paths();
    let folder = paths
        .config
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_default();
    let shown = folder.display().to_string();
    rsx! {
        div { class: "about",
            div { class: "logo", dangerous_inner_html: include_str!("../../../../assets/macos/icon.svg") }
            h2 { class: "name", "Paneleter" }
            p { class: "version", "Version {env!(\"CARGO_PKG_VERSION\")}" }
            p { class: "tagline", "Gives windows predictable places on each display." }
        }
        Section { title: "Configuration",
            Row { label: "Folder", note: "{shown}",
                button {
                    class: "button",
                    onclick: move |_| open(folder.as_os_str()),
                    Icon { paths: icons::FOLDER_OPEN }
                    "Open Folder"
                }
            }
        }
        Section { title: "Links",
            for (label, path) in [
                ("Source code", ""),
                ("Releases", "/releases"),
                ("Report an issue", "/issues"),
            ] {
                Row { label: "{label}",
                    button {
                        class: "button",
                        onclick: move |_| open(OsStr::new(&format!("{REPOSITORY}{path}"))),
                        Icon { paths: icons::EXTERNAL_LINK }
                        "Open"
                    }
                }
            }
        }
        p { class: "credit", "© 2026 Alisue · MIT License" }
    }
}

/// Opens a folder in Finder or a page in the default browser.
fn open(target: &OsStr) {
    if let Err(error) = std::process::Command::new("open").arg(target).spawn() {
        tracing::debug!(%error, "open failed");
    }
}
