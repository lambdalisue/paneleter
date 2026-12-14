//! What the running daemon offers the settings window.

use std::cell::RefCell;
use std::path::Path;
use std::process::Command;
use std::rc::Rc;

use paneleter_core::AttributeValue;
use paneleter_settings::{Host, LiveDisplay, LiveWindow, Paths};

use crate::control::Operation;
use crate::daemon::{Started, carry_out};

pub struct DaemonHost {
    pub started: Rc<RefCell<Option<Started>>>,
    pub paths: Paths,
    /// The status item, the socket and the rest that live as long as the daemon.
    pub _kept: Box<dyn std::any::Any>,
}

fn text(value: Option<&AttributeValue>) -> String {
    match value {
        Some(AttributeValue::String(text)) => text.clone(),
        _ => String::new(),
    }
}

fn open(arguments: &[&std::ffi::OsStr]) {
    if let Err(error) = Command::new("/usr/bin/open").args(arguments).status() {
        tracing::warn!(%error, "could not open");
    }
}

impl Host for DaemonHost {
    fn paths(&self) -> Paths {
        self.paths.clone()
    }

    fn opens_at_login(&self) -> bool {
        paneleter_macos::opens_at_login()
    }

    fn set_opens_at_login(&self, open: bool) -> Result<(), String> {
        paneleter_macos::set_opens_at_login(open)
    }

    fn accessibility(&self) -> bool {
        paneleter_macos::is_trusted(false)
    }

    fn open_accessibility_settings(&self) {
        open(&[
            "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility"
                .as_ref(),
        ]);
    }

    fn displays(&self) -> Vec<LiveDisplay> {
        let started = self.started.borrow();
        let Some(started) = started.as_ref() else {
            return Vec::new();
        };
        let Ok(session) = started.session.try_borrow() else {
            return Vec::new();
        };
        let observations = session.rule_observations();
        session
            .display_layouts()
            .into_iter()
            .map(|display| LiveDisplay {
                attributes: observations
                    .displays
                    .iter()
                    .find(|observed| observed.id == display.display)
                    .map(|observed| observed.attributes.clone())
                    .unwrap_or_default(),
                name: display.name,
                layout: display.layout,
                family: display.family,
            })
            .collect()
    }

    fn windows(&self) -> Vec<LiveWindow> {
        let started = self.started.borrow();
        let Some(started) = started.as_ref() else {
            return Vec::new();
        };
        let Ok(session) = started.session.try_borrow() else {
            return Vec::new();
        };
        session
            .rule_observations()
            .windows
            .into_iter()
            .map(|window| LiveWindow {
                application: text(window.attributes.get("application.name")),
                title: text(window.attributes.get("title")),
                attributes: window.attributes,
            })
            .collect()
    }

    fn run(&self, command: &str) -> Result<(), String> {
        carry_out(&self.started, command.parse::<Operation>()?)
    }

    fn record_hotkeys(&self, recording: bool) {
        let started = self.started.borrow();
        if let Some(started) = started.as_ref()
            && let Ok(mut session) = started.session.try_borrow_mut()
        {
            session.suspend_hotkeys(recording);
        }
    }

    fn reveal(&self, path: &Path) {
        open(&["-R".as_ref(), path.as_os_str()]);
    }
}
