use std::collections::{BTreeMap, BTreeSet};

use crate::{Config, Layout, Rect};

/// A window, as the platform identifies it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WindowId(pub u64);

/// A display, as the platform identifies it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DisplayId(pub u64);

/// A Space (a virtual desktop), as the platform identifies it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SpaceId(pub u64);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisplayInfo {
    pub id: DisplayId,
    /// The name the system gives the display, matched against the layout
    /// file.
    pub name: String,
    /// The part of the display windows may use.
    pub frame: Rect,
    /// The Space the display is showing.
    pub space: SpaceId,
}

/// What the platform reports, and what the user asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    DisplaysChanged(Vec<DisplayInfo>),
    SpaceShown {
        display: DisplayId,
        space: SpaceId,
    },
    WindowOpened {
        window: WindowId,
        space: SpaceId,
    },
    WindowClosed {
        window: WindowId,
    },
    WindowFocused {
        window: WindowId,
    },
    /// The window's frame changed, whoever changed it. The platform reports
    /// a move and a resize that happen together as one event.
    WindowMoved {
        window: WindowId,
        frame: Rect,
    },
    WindowSpaceChanged {
        window: WindowId,
        space: SpaceId,
    },
    ConfigChanged(Config),
    Request(Request),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Request {
    Place(String),
    LayoutUse(String),
}

/// What the platform is asked to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effect {
    SetFrame { window: WindowId, frame: Rect },
}

/// A display as paneleter tracks it.
#[derive(Debug, Clone)]
struct Screen {
    name: String,
    frame: Rect,
    /// The layout in effect, or `None` when no entry of the layout file
    /// applies to the display and paneleter leaves it alone.
    layout: Option<String>,
}

#[derive(Debug, Clone)]
struct Window {
    space: SpaceId,
    /// The panel index the window was sent to. It is kept when the layout in
    /// effect has no such panel, so the window returns there when a layout
    /// that has it is back in effect.
    panel: Option<usize>,
    /// When the window last came to the front of its panel; the larger, the
    /// nearer the front.
    raised: u64,
}

/// Everything paneleter knows about the windows it manages. `handle` turns
/// each event into the effects the platform must carry out.
pub struct State {
    config: Config,
    screens: BTreeMap<DisplayId, Screen>,
    /// The display each known Space belongs to.
    spaces: BTreeMap<SpaceId, DisplayId>,
    windows: BTreeMap<WindowId, Window>,
    focused: Option<WindowId>,
    /// The frame last requested for each window, so an unchanged frame is
    /// not sent again.
    frames: BTreeMap<WindowId, Rect>,
    /// Windows whose next reported move is the result of a requested frame.
    /// The system may adjust a requested frame, for example to a minimum
    /// size, so the reported frame is not compared with the requested one.
    pending: BTreeSet<WindowId>,
    clock: u64,
}

impl State {
    pub fn new(config: Config) -> Self {
        State {
            config,
            screens: BTreeMap::new(),
            spaces: BTreeMap::new(),
            windows: BTreeMap::new(),
            focused: None,
            frames: BTreeMap::new(),
            pending: BTreeSet::new(),
            clock: 0,
        }
    }

    pub fn handle(&mut self, event: Event) -> Vec<Effect> {
        let mut dirty = BTreeSet::new();
        match event {
            Event::DisplaysChanged(displays) => {
                let previous = std::mem::take(&mut self.screens);
                for info in displays {
                    let kept = previous.get(&info.id).and_then(|s| s.layout.clone());
                    let layout = self.layout_for(&info.name, kept);
                    self.screens.insert(
                        info.id,
                        Screen {
                            name: info.name,
                            frame: info.frame,
                            layout,
                        },
                    );
                    self.spaces.insert(info.space, info.id);
                }
                dirty.extend(self.spaces.keys().copied());
            }
            Event::SpaceShown { display, space } => {
                self.spaces.insert(space, display);
                dirty.insert(space);
            }
            Event::WindowOpened { window, space } => {
                self.windows.insert(
                    window,
                    Window {
                        space,
                        panel: None,
                        raised: 0,
                    },
                );
            }
            Event::WindowClosed { window } => {
                if let Some(closed) = self.windows.remove(&window) {
                    dirty.insert(closed.space);
                }
                self.frames.remove(&window);
                self.pending.remove(&window);
                if self.focused == Some(window) {
                    self.focused = None;
                }
            }
            Event::WindowFocused { window } => {
                self.focused = Some(window);
                self.clock += 1;
                if let Some(focused) = self.windows.get_mut(&window) {
                    focused.raised = self.clock;
                    dirty.insert(focused.space);
                }
            }
            Event::WindowMoved { window, .. } => {
                if !self.pending.remove(&window)
                    && let Some(moved) = self.windows.get_mut(&window)
                    && moved.panel.take().is_some()
                {
                    self.frames.remove(&window);
                    dirty.insert(moved.space);
                }
            }
            Event::WindowSpaceChanged { window, space } => {
                if let Some(moved) = self.windows.get_mut(&window) {
                    dirty.insert(moved.space);
                    dirty.insert(space);
                    moved.space = space;
                }
            }
            Event::ConfigChanged(config) => {
                self.config = config;
                let screens: Vec<(DisplayId, String, Option<String>)> = self
                    .screens
                    .iter()
                    .map(|(id, s)| (*id, s.name.clone(), s.layout.clone()))
                    .collect();
                for (id, name, kept) in screens {
                    let layout = self.layout_for(&name, kept);
                    if let Some(screen) = self.screens.get_mut(&id) {
                        screen.layout = layout;
                    }
                }
                dirty.extend(self.spaces.keys().copied());
            }
            Event::Request(Request::Place(reference)) => {
                if let Some((window, space)) = self.focused_window()
                    && let Some((_, layout)) = self.layout_of_space(space)
                    && let Some(panel) = layout.panel(&reference)
                {
                    self.clock += 1;
                    let placed = self.windows.get_mut(&window).expect("focused window");
                    placed.panel = Some(panel);
                    placed.raised = self.clock;
                    dirty.insert(space);
                }
            }
            Event::Request(Request::LayoutUse(name)) => {
                if let Some((_, space)) = self.focused_window()
                    && let Some(&display) = self.spaces.get(&space)
                    && let Some(screen) = self.screens.get(&display)
                    && let Some(entry) = self.config.display(&screen.name)
                    && entry.layouts.contains(&name)
                {
                    self.screens
                        .get_mut(&display)
                        .expect("known display")
                        .layout = Some(name);
                    dirty.extend(
                        self.spaces
                            .iter()
                            .filter(|(_, d)| **d == display)
                            .map(|(s, _)| *s),
                    );
                }
            }
        }
        let mut effects: BTreeMap<WindowId, Rect> = BTreeMap::new();
        for space in dirty {
            effects.extend(self.lay_out(space));
        }
        effects
            .into_iter()
            .map(|(window, frame)| Effect::SetFrame { window, frame })
            .collect()
    }

    /// The layout to put in effect on the display called `name`: the one
    /// `kept` names while it is still listed for it, the first listed
    /// otherwise.
    fn layout_for(&self, name: &str, kept: Option<String>) -> Option<String> {
        let entry = self.config.display(name)?;
        match kept {
            Some(kept) if entry.layouts.contains(&kept) => Some(kept),
            _ => entry.layouts.first().cloned(),
        }
    }

    fn focused_window(&self) -> Option<(WindowId, SpaceId)> {
        let window = self.focused?;
        Some((window, self.windows.get(&window)?.space))
    }

    fn layout_of_space(&self, space: SpaceId) -> Option<(&Screen, &Layout)> {
        let screen = self.screens.get(self.spaces.get(&space)?)?;
        let layout = self.config.layouts.get(screen.layout.as_ref()?)?;
        Some((screen, layout))
    }

    /// The new frames of the windows in `space` whose frame changed.
    fn lay_out(&mut self, space: SpaceId) -> Vec<(WindowId, Rect)> {
        let Some((screen, layout)) = self.layout_of_space(space) else {
            return Vec::new();
        };
        let mut stacks: BTreeMap<usize, Vec<(u64, WindowId)>> = BTreeMap::new();
        for (&id, window) in &self.windows {
            if window.space == space
                && let Some(panel) = window.panel
                && panel < layout.panels.len()
            {
                stacks.entry(panel).or_default().push((window.raised, id));
            }
        }
        let occupied: BTreeSet<usize> = stacks.keys().copied().collect();
        let areas = layout.areas(self.config.grid, self.config.gap, screen.frame, &occupied);
        let mut changed = Vec::new();
        for (panel, mut stack) in stacks {
            stack.sort();
            let frames = self.config.stack.cascade(areas[&panel], stack.len());
            for ((_, window), frame) in stack.into_iter().zip(frames) {
                if self.frames.get(&window) != Some(&frame) {
                    self.frames.insert(window, frame);
                    self.pending.insert(window);
                    changed.push((window, frame));
                }
            }
        }
        changed
    }
}

#[cfg(test)]
mod tests;
