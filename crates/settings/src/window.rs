//! The window itself, drawn by Dioxus in a web view on the main thread.

mod about;
mod general;
mod hotkeys;
mod icons;
mod layouts;
mod rules;
mod widgets;

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use dioxus::desktop::tao::event::{Event, WindowEvent};
use dioxus::desktop::tao::event_loop::EventLoopBuilder;
use dioxus::desktop::tao::platform::macos::{ActivationPolicy, EventLoopExtMacOS};
use dioxus::desktop::{
    Config, LogicalSize, WindowBuilder, WindowCloseBehaviour, muda, use_wry_event_handler,
};
use dioxus::prelude::*;

use crate::{Host, TomlFile};

thread_local! {
    static HOST: RefCell<Option<Rc<dyn Host>>> = const { RefCell::new(None) };
    static SHOW: RefCell<Option<Box<dyn Fn()>>> = const { RefCell::new(None) };
}

/// Runs the application with the window prepared but hidden, until Paneleter
/// stops; the process ends with it.
///
/// The event loop creates the application object, so it is made first, and
/// `setup` — everything else that touches the application — runs after it.
/// Only a failed `setup` returns.
pub fn run<E>(setup: impl FnOnce() -> Result<Rc<dyn Host>, E>) -> E {
    let mut event_loop = EventLoopBuilder::with_user_event().build();
    event_loop.set_activation_policy(ActivationPolicy::Accessory);
    let host = match setup() {
        Ok(host) => host,
        Err(error) => return error,
    };
    HOST.with(|slot| *slot.borrow_mut() = Some(host));
    let window = WindowBuilder::new()
        .with_title("Paneleter Settings")
        .with_inner_size(LogicalSize::new(1040., 760.))
        .with_min_inner_size(LogicalSize::new(820., 560.))
        .with_visible(false);
    let config = Config::new()
        .with_event_loop(event_loop)
        .with_window(window)
        .with_menu(menu())
        .with_close_behaviour(WindowCloseBehaviour::WindowHides)
        .with_custom_head(format!(
            "<style>{}</style>",
            include_str!("window/style.css")
        ))
        .with_custom_event_handler(|event, _| {
            if let Event::Reopen { .. } = event {
                show();
            }
        });
    dioxus::LaunchBuilder::desktop()
        .with_cfg(config)
        .launch(App);
    unreachable!("the desktop launcher ends the process")
}

/// Shows the window and brings it to the front.
pub fn show() {
    SHOW.with(|slot| {
        if let Some(show) = slot.borrow().as_ref() {
            show();
        }
    });
}

/// An edit menu for the text fields, and a window menu to close the window.
/// The default menu would quit the whole of Paneleter with Command-Q.
fn menu() -> muda::Menu {
    use muda::{PredefinedMenuItem, Submenu};
    let menu = muda::Menu::new();
    let app = Submenu::with_items(
        "Paneleter",
        true,
        &[
            &PredefinedMenuItem::hide(None),
            &PredefinedMenuItem::hide_others(None),
        ],
    );
    let edit = Submenu::with_items(
        "Edit",
        true,
        &[
            &PredefinedMenuItem::undo(None),
            &PredefinedMenuItem::redo(None),
            &PredefinedMenuItem::separator(),
            &PredefinedMenuItem::cut(None),
            &PredefinedMenuItem::copy(None),
            &PredefinedMenuItem::paste(None),
            &PredefinedMenuItem::select_all(None),
        ],
    );
    let window = Submenu::with_items(
        "Window",
        true,
        &[
            &PredefinedMenuItem::close_window(None),
            &PredefinedMenuItem::minimize(None),
        ],
    );
    for item in [app, edit, window].into_iter().flatten() {
        let _ = menu.append(&item);
    }
    menu
}

pub(crate) fn host() -> Rc<dyn Host> {
    HOST.with(|slot| Rc::clone(slot.borrow().as_ref().expect("set before launch")))
}

/// One of the files the window edits, as last read from disk.
#[derive(Clone)]
pub(crate) struct Doc {
    pub path: PathBuf,
    pub file: Result<TomlFile, String>,
}

impl Doc {
    fn load(path: PathBuf) -> Self {
        let file = match std::fs::read_to_string(&path) {
            Ok(text) => {
                TomlFile::parse(text).map_err(|error| format!("{}: {error}", path.display()))
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => TomlFile::parse(""),
            Err(error) => Err(format!("{}: {error}", path.display())),
        };
        Self { path, file }
    }

    /// Changes the file with `change` and saves it; a file that is not
    /// valid is left alone.
    pub fn edit(&mut self, change: impl FnOnce(&mut TomlFile)) -> Result<(), String> {
        let file = self.file.as_mut().map_err(|error| error.clone())?;
        change(file);
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|error| format!("{}: {error}", parent.display()))?;
        }
        std::fs::write(&self.path, file.text())
            .map_err(|error| format!("{}: {error}", self.path.display()))
    }

    pub fn read<T>(&self, read: impl FnOnce(&TomlFile) -> T) -> Option<T> {
        self.file.as_ref().ok().map(read)
    }
}

/// The files the window edits, shared by every page.
#[derive(Clone, Copy)]
pub(crate) struct Store {
    pub config: Signal<Doc>,
    pub layouts: Signal<Doc>,
    pub hotkeys: Signal<Doc>,
    pub rules: Signal<Doc>,
    /// The last problem saving, shown until the next change.
    pub problem: Signal<Option<String>>,
    /// Bumped whenever live state may have changed, to read it again.
    pub tick: Signal<u64>,
}

impl Store {
    fn reload(mut self) {
        let paths = host().paths();
        self.config.set(Doc::load(paths.config));
        self.layouts.set(Doc::load(paths.layouts));
        self.hotkeys.set(Doc::load(paths.hotkeys));
        self.rules.set(Doc::load(paths.rules));
        *self.tick.write() += 1;
    }

    pub fn edit(mut self, mut doc: Signal<Doc>, change: impl FnOnce(&mut TomlFile)) {
        let outcome = doc.write().edit(change);
        self.problem.set(outcome.err());
        *self.tick.write() += 1;
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Page {
    General,
    Layouts,
    Displays,
    DisplayRules,
    WindowRules,
    Hotkeys,
    Borders,
    Snapshots,
    About,
}

impl Page {
    const ALL: [Page; 9] = [
        Page::General,
        Page::Layouts,
        Page::Displays,
        Page::DisplayRules,
        Page::WindowRules,
        Page::Hotkeys,
        Page::Borders,
        Page::Snapshots,
        Page::About,
    ];

    fn title(self) -> &'static str {
        match self {
            Page::General => "General",
            Page::Layouts => "Layouts",
            Page::Displays => "Displays",
            Page::DisplayRules => "Display rules",
            Page::WindowRules => "Window rules",
            Page::Hotkeys => "Hotkeys",
            Page::Borders => "Borders",
            Page::Snapshots => "Snapshots",
            Page::About => "About",
        }
    }

    fn icon(self) -> &'static str {
        match self {
            Page::General => icons::SETTINGS,
            Page::Layouts => icons::LAYOUT_GRID,
            Page::Displays => icons::DEVICE_DESKTOP,
            Page::DisplayRules => icons::DEVICE_DESKTOP_COG,
            Page::WindowRules => icons::APP_WINDOW,
            Page::Hotkeys => icons::KEYBOARD,
            Page::Borders => icons::SQUARE_ROUNDED,
            Page::Snapshots => icons::HISTORY,
            Page::About => icons::INFO_CIRCLE,
        }
    }
}

#[component]
fn App() -> Element {
    let paths = use_hook(|| host().paths());
    let store = use_context_provider(|| Store {
        config: Signal::new(Doc::load(paths.config.clone())),
        layouts: Signal::new(Doc::load(paths.layouts.clone())),
        hotkeys: Signal::new(Doc::load(paths.hotkeys.clone())),
        rules: Signal::new(Doc::load(paths.rules.clone())),
        problem: Signal::new(None),
        tick: Signal::new(0),
    });
    let mut page = use_context_provider(|| Signal::new(Page::General));
    use_hook(|| {
        let desktop = dioxus::desktop::window();
        SHOW.with(|slot| {
            *slot.borrow_mut() = Some(Box::new(move || {
                desktop.window.set_visible(true);
                desktop.window.set_focus();
                store.reload();
            }))
        });
    });
    use_wry_event_handler(move |event, _| {
        if let Event::WindowEvent {
            event: WindowEvent::Focused(true),
            ..
        } = event
        {
            store.reload();
        }
    });
    let current = page();
    rsx! {
        div { class: "shell",
            nav { class: "sidebar", aria_label: "Settings sections",
                for item in Page::ALL {
                    button {
                        class: if item == current { "nav-item current" } else { "nav-item" },
                        onclick: move |_| page.set(item),
                        icons::Icon { paths: item.icon() }
                        span { "{item.title()}" }
                    }
                }
            }
            main { class: "content",
                header { class: "page-header",
                    h1 { "{current.title()}" }
                }
                if let Some(problem) = (store.problem)() {
                    div { class: "banner error", "{problem}" }
                }
                div { class: "page",
                    match current {
                        Page::General => rsx! { general::General {} },
                        Page::Layouts => rsx! { layouts::Layouts {} },
                        Page::Displays => rsx! { layouts::Displays {} },
                        Page::DisplayRules => rsx! { rules::DisplayRules {} },
                        Page::WindowRules => rsx! { rules::WindowRules {} },
                        Page::Hotkeys => rsx! { hotkeys::Hotkeys {} },
                        Page::Borders => rsx! { general::Borders {} },
                        Page::Snapshots => rsx! { general::Snapshots {} },
                        Page::About => rsx! { about::About {} },
                    }
                }
            }
        }
    }
}
