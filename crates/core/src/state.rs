use std::collections::{BTreeMap, BTreeSet};

mod recovery;

use crate::geometry::{Bounds, nearest};
use crate::{Direction, Hotkey, HotkeyFile, Layout, LayoutFile, Point, Rect};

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
    /// Full display bounds, independent of menu bars and Dock.
    pub bounds: Rect,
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
    /// A Space belongs to a display, without making that Space visible.
    SpaceDiscovered {
        display: DisplayId,
        space: SpaceId,
    },
    WindowOpened {
        window: WindowId,
        space: SpaceId,
    },
    /// The latest frame, including initial discovery and platform-adjusted
    /// frames from our own effects; observing it does not release a panel.
    WindowFrameObserved {
        window: WindowId,
        frame: Rect,
    },
    WindowClosed {
        window: WindowId,
    },
    WindowFocused {
        window: WindowId,
    },
    /// The focus moved to a window paneleter does not manage, such as a
    /// dialog or the desktop, so commands have no window to act on.
    UnmanagedFocused,
    /// Someone other than paneleter changed the window's frame. The platform
    /// drops the notifications its own `SetFrame` causes, because only it
    /// knows which ones they are: the system may adjust a requested frame
    /// or merge several changes into one notification. It reports a move
    /// and a resize that happen together as one event.
    WindowMoved {
        window: WindowId,
        frame: Rect,
    },
    WindowSpaceChanged {
        window: WindowId,
        space: SpaceId,
    },
    /// The user started dragging the window with the pointer. Until the
    /// drag ends, its moves and Space changes are held back, so the drop can
    /// still decide what happens to its panel.
    WindowDragStarted {
        window: WindowId,
    },
    /// The pointer was released, ending the window's drag.
    WindowDragEnded {
        window: WindowId,
    },
    /// The pointer was released with the activation key held, ending the
    /// window's drag at `point`. The window goes into the base panel under
    /// the point; with none there, the drag ends as `WindowDragEnded` does.
    WindowDropped {
        window: WindowId,
        point: Point,
    },
    LayoutFileChanged(LayoutFile),
    HotkeyFileChanged(HotkeyFile),
    /// A bound hotkey was pressed.
    HotkeyPressed(Hotkey),
    Request(Request),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Request {
    Place(String),
    PlaceAtCenter,
    TogglePlacement,
    LayoutUse(String),
    LayoutNext,
    FocusPanel(String),
    FocusStack(StackDirection),
    Move(Direction),
    Swap(Direction),
    SwapPanel(String),
    Focus(Direction),
    MoveDisplay(Direction),
    FocusDisplay(Direction),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StackDirection {
    Next,
    Previous,
}

/// What the platform is asked to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effect {
    SetFrame {
        window: WindowId,
        frame: Rect,
    },
    Focus {
        window: WindowId,
    },
    /// A focus command found no window to focus, which the user should
    /// hear about rather than see nothing happen.
    NothingToFocus,
}

/// A base panel of a layout in effect, where it lies on its display.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PanelArea {
    pub display: DisplayId,
    /// The Space the display is showing, which a drop lands on.
    pub space: SpaceId,
    /// The panel number, counted from one.
    pub number: usize,
    pub alias: Option<String>,
    pub frame: Rect,
}

/// A base panel with the hotkeys that lead into it: by its number or
/// alias, or by direction from the focused window's panel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PanelHint {
    pub area: PanelArea,
    /// Whether the focused window is in this panel.
    pub focused: bool,
    pub focus: Vec<Hotkey>,
    pub moves: Vec<Hotkey>,
    pub swaps: Vec<Hotkey>,
}

/// A connected display with the layout in effect and those it switches
/// among.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisplayLayouts {
    pub display: DisplayId,
    pub name: String,
    pub layout: Option<String>,
    pub family: Vec<String>,
}

/// Another display, as the display commands reach it from the one under the
/// pointer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisplayHint {
    pub display: DisplayId,
    pub frame: Rect,
    pub direction: Direction,
    /// The hotkeys bound to focusing the display.
    pub focus: Vec<Hotkey>,
    /// The hotkeys bound to moving the focused window there.
    pub moves: Vec<Hotkey>,
}

/// A read-only view of a window's placement for platform presentation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowStatus {
    pub window: WindowId,
    /// The panel number, counted from one, or no panel for a free window.
    pub panel: Option<usize>,
    pub focused: bool,
    /// Its managed display is showing the window's Space. The platform
    /// additionally determines whether the window is minimized or hidden.
    pub shown: bool,
}

/// A display as paneleter tracks it.
#[derive(Debug, Clone)]
struct Screen {
    name: String,
    bounds: Rect,
    frame: Rect,
    /// The layout in effect, or `None` when no entry of the layout file
    /// applies to the display and paneleter leaves it alone.
    layout: Option<String>,
    /// The Space the display is showing.
    space: SpaceId,
}

#[derive(Debug, Clone)]
struct Window {
    space: SpaceId,
    /// The assigned panel index, remapped when the layout changes.
    panel: Option<usize>,
    /// When the window last came to the front of its panel; the larger, the
    /// nearer the front.
    raised: u64,
    /// Focus changes the cascade order, so traversal keeps its own order
    /// to let repeated commands reach more than two windows.
    placed: u64,
    frame: Option<Rect>,
    restore: Option<Restore>,
    drag: Option<Drag>,
    /// The panel this window held in each layout of its display, kept while
    /// layout changes alone move it, so returning to a layout undoes the
    /// stacking a smaller one forced.
    recall: BTreeMap<String, usize>,
}

/// What happened to a window while the user held it.
#[derive(Debug, Clone, Copy, Default)]
struct Drag {
    /// The frame when the drag began: the free frame to restore when a
    /// drop places a window that was free.
    origin: Option<Rect>,
    moved: bool,
    space: Option<SpaceId>,
}

#[derive(Debug, Clone, Copy)]
struct Restore {
    space: SpaceId,
    frame: Rect,
}

/// Everything paneleter knows about the windows it manages. `handle` turns
/// each event into the effects the platform must carry out.
pub struct State {
    file: LayoutFile,
    families: BTreeMap<DisplayId, Vec<String>>,
    hotkeys: HotkeyFile,
    screens: BTreeMap<DisplayId, Screen>,
    /// The display each known Space belongs to.
    spaces: BTreeMap<SpaceId, DisplayId>,
    windows: BTreeMap<WindowId, Window>,
    focused: Option<WindowId>,
    /// The window last focused on each display.
    last_focused: BTreeMap<DisplayId, WindowId>,
    /// The frame last requested for each window, so an unchanged frame is
    /// not sent again.
    frames: BTreeMap<WindowId, Rect>,
    clock: u64,
    paused: bool,
}

impl State {
    pub fn new(file: LayoutFile) -> Self {
        State {
            file,
            families: BTreeMap::new(),
            hotkeys: HotkeyFile::default(),
            screens: BTreeMap::new(),
            spaces: BTreeMap::new(),
            windows: BTreeMap::new(),
            focused: None,
            last_focused: BTreeMap::new(),
            frames: BTreeMap::new(),
            clock: 0,
            paused: false,
        }
    }

    /// The Space currently tracked for a managed window.
    pub fn window_space(&self, window: WindowId) -> Option<SpaceId> {
        self.windows.get(&window).map(|window| window.space)
    }

    pub fn window_statuses(&self) -> Vec<WindowStatus> {
        self.windows
            .iter()
            .map(|(&id, window)| {
                let shown = self
                    .layout_of_space(window.space)
                    .is_some_and(|(screen, _)| screen.space == window.space);
                WindowStatus {
                    window: id,
                    panel: window.panel.map(|index| index + 1),
                    focused: self.focused == Some(id),
                    shown,
                }
            })
            .collect()
    }

    /// The panel frame to outline, only while the window is presented there.
    pub fn placement_frame(&self, window: WindowId, observed: Rect) -> Option<Rect> {
        let known = self.windows.get(&window)?;
        let (screen, _) = self.layout_of_space(known.space)?;
        if self.paused
            || known.panel.is_none()
            || known.drag.is_some()
            || screen.space != known.space
        {
            return None;
        }
        let expected = self.frames.get(&window).copied().or_else(|| {
            // A refused frame readback invalidates the request cache, but the
            // panel's geometry remains the placement target.
            self.layout_frames(known.space)
                .into_iter()
                .find_map(|(id, frame)| (id == window).then_some(frame))
        })?;
        (expected == observed).then_some(expected)
    }

    pub fn handle(&mut self, event: Event) -> Vec<Effect> {
        if !self.paused {
            return self.step(event);
        }
        let event = match event {
            Event::Request(_)
            | Event::WindowDragStarted { .. }
            | Event::WindowDragEnded { .. }
            | Event::WindowDropped { .. } => return Vec::new(),
            Event::WindowMoved { window, frame } => Event::WindowFrameObserved { window, frame },
            event => event,
        };
        self.step(event);
        self.frames.clear();
        Vec::new()
    }

    /// Stops moving windows and taking requests, while still following what
    /// happens to windows so that [`State::resume`] can put them back.
    pub fn pause(&mut self) {
        self.paused = true;
        self.frames.clear();
        for window in self.windows.values_mut() {
            window.drag = None;
        }
    }

    pub fn is_paused(&self) -> bool {
        self.paused
    }

    /// Takes up window management again, moving every placed window back
    /// into its panel.
    pub fn resume(&mut self) -> Vec<Effect> {
        if !std::mem::take(&mut self.paused) {
            return Vec::new();
        }
        let spaces: BTreeSet<SpaceId> = self.windows.values().map(|w| w.space).collect();
        spaces
            .into_iter()
            .flat_map(|space| self.lay_out(space))
            .map(|(window, frame)| Effect::SetFrame { window, frame })
            .collect()
    }

    fn step(&mut self, event: Event) -> Vec<Effect> {
        let mut dirty = BTreeSet::new();
        let mut focus = None;
        let mut effects: BTreeMap<WindowId, Rect> = BTreeMap::new();
        let mut earlier = Vec::new();
        let focusing = matches!(
            event,
            Event::Request(
                Request::Focus(_)
                    | Request::FocusDisplay(_)
                    | Request::FocusPanel(_)
                    | Request::FocusStack(_)
            )
        );
        match event {
            Event::DisplaysChanged(displays) => {
                let previous = std::mem::take(&mut self.screens);
                for info in displays {
                    let kept = previous.get(&info.id).and_then(|s| s.layout.clone());
                    let layout = self.layout_for(info.id, info.bounds, kept);
                    self.screens.insert(
                        info.id,
                        Screen {
                            name: info.name,
                            bounds: info.bounds,
                            frame: info.frame,
                            layout,
                            space: info.space,
                        },
                    );
                    self.spaces.insert(info.space, info.id);
                }
                self.remap_windows(&self.file.clone(), &previous);
                dirty.extend(self.spaces.keys().copied());
            }
            Event::SpaceShown { display, space } => {
                self.spaces.insert(space, display);
                if let Some(screen) = self.screens.get_mut(&display) {
                    screen.space = space;
                }
                dirty.insert(space);
            }
            Event::SpaceDiscovered { display, space } => {
                if self.screens.contains_key(&display)
                    && self.spaces.insert(space, display) != Some(display)
                {
                    dirty.insert(space);
                }
            }
            Event::WindowOpened { window, space } => {
                self.windows.insert(
                    window,
                    Window {
                        space,
                        panel: None,
                        raised: 0,
                        placed: 0,
                        frame: None,
                        restore: None,
                        drag: None,
                        recall: BTreeMap::new(),
                    },
                );
            }
            Event::WindowFrameObserved { window, frame } => {
                if self
                    .frames
                    .get(&window)
                    .is_some_and(|requested| *requested != frame)
                {
                    self.frames.remove(&window);
                }
                if let Some(known) = self.windows.get_mut(&window) {
                    known.frame = Some(frame);
                }
            }
            Event::WindowClosed { window } => {
                if let Some(closed) = self.windows.remove(&window) {
                    dirty.insert(closed.space);
                }
                self.frames.remove(&window);
                if self.focused == Some(window) {
                    self.focused = None;
                }
            }
            Event::UnmanagedFocused => {
                self.focused = None;
            }
            Event::WindowFocused { window } => {
                self.focused = Some(window);
                self.clock += 1;
                if let Some(focused) = self.windows.get_mut(&window) {
                    focused.raised = self.clock;
                    dirty.insert(focused.space);
                }
                self.note_focus(window);
            }
            Event::WindowMoved { window, frame } => {
                if let Some(moved) = self.windows.get_mut(&window) {
                    moved.frame = Some(frame);
                    if let Some(drag) = &mut moved.drag {
                        drag.moved = true;
                    } else if moved.panel.take().is_some() {
                        moved.restore = None;
                        self.frames.remove(&window);
                        dirty.insert(moved.space);
                    }
                }
            }
            Event::WindowDragStarted { window } => {
                if let Some(dragged) = self.windows.get_mut(&window) {
                    dragged.drag = Some(Drag {
                        origin: dragged.frame,
                        ..Drag::default()
                    });
                }
            }
            Event::WindowDragEnded { window } => {
                let Some(dragged) = self.windows.get_mut(&window) else {
                    return Vec::new();
                };
                let Some(drag) = dragged.drag.take() else {
                    return Vec::new();
                };
                dirty.insert(dragged.space);
                if let (true, Some(frame)) = (drag.moved, dragged.frame) {
                    earlier.extend(self.handle(Event::WindowMoved { window, frame }));
                }
                if let Some(space) = drag.space {
                    earlier.extend(self.handle(Event::WindowSpaceChanged { window, space }));
                }
            }
            Event::WindowDropped { window, point } => {
                let Some(target) = self.panel_at(point) else {
                    return self.handle(Event::WindowDragEnded { window });
                };
                let Some(dropped) = self.windows.get_mut(&window) else {
                    return Vec::new();
                };
                let Some(drag) = dropped.drag.take() else {
                    return Vec::new();
                };
                let (from, free) = (dropped.space, dropped.panel.is_none());
                self.put(window, target.space, target.number - 1);
                if free {
                    self.windows.get_mut(&window).expect("known window").restore =
                        drag.origin.map(|frame| Restore { space: from, frame });
                }
                self.frames.remove(&window);
                dirty.insert(from);
                dirty.insert(target.space);
            }
            Event::WindowSpaceChanged { window, space } => {
                if let Some(drag) = self.windows.get_mut(&window).and_then(|w| w.drag.as_mut()) {
                    drag.space = Some(space);
                    return Vec::new();
                }
                if let Some(moved) = self.windows.get_mut(&window) {
                    dirty.insert(moved.space);
                    dirty.insert(space);
                    moved.space = space;
                }
                if self.focused == Some(window) {
                    self.note_focus(window);
                }
            }
            Event::HotkeyFileChanged(file) => {
                self.hotkeys = file;
            }
            Event::HotkeyPressed(hotkey) => {
                return match self.hotkeys.bindings.get(&hotkey) {
                    Some(request) => self.handle(Event::Request(request.clone())),
                    None => Vec::new(),
                };
            }
            Event::LayoutFileChanged(file) => {
                let previous_file = std::mem::replace(&mut self.file, file);
                let previous_screens = self.screens.clone();
                let screens: Vec<(DisplayId, Rect, Option<String>)> = self
                    .screens
                    .iter()
                    .map(|(id, s)| (*id, s.bounds, s.layout.clone()))
                    .collect();
                for (id, bounds, kept) in screens {
                    let layout = self.layout_for(id, bounds, kept);
                    if let Some(screen) = self.screens.get_mut(&id) {
                        screen.layout = layout;
                    }
                }
                self.remap_windows(&previous_file, &previous_screens);
                dirty.extend(self.spaces.keys().copied());
            }
            Event::Request(Request::TogglePlacement) => {
                if let Some((window, space)) = self.focused_window() {
                    if self.windows[&window].panel.is_none() {
                        return self.handle(Event::Request(Request::PlaceAtCenter));
                    }
                    if let Some(original) = self.windows[&window].restore {
                        let restored = self.windows.get_mut(&window).expect("focused window");
                        restored.panel = None;
                        restored.frame = Some(original.frame);
                        restored.restore = None;
                        self.frames.remove(&window);
                        dirty.insert(space);
                        effects.insert(window, original.frame);
                        self.note_focus(window);
                    }
                }
            }
            Event::Request(Request::PlaceAtCenter) => {
                if let Some((window, space)) = self.focused_window()
                    && let Some(panel) = self.panel_at_window_center(window, space)
                {
                    self.put(window, space, panel);
                    dirty.insert(space);
                }
            }
            Event::Request(Request::Place(reference)) => {
                if let Some((window, space)) = self.focused_window()
                    && let Some((_, layout)) = self.layout_of_space(space)
                    && let Some(panel) = layout.panel(&reference)
                {
                    self.put(window, space, panel);
                    dirty.insert(space);
                }
            }
            Event::Request(Request::FocusStack(direction)) => {
                if let Some((window, space, panel, _)) = self.focused_in_panel() {
                    let mut stack: Vec<_> = self
                        .windows
                        .iter()
                        .filter(|(_, w)| w.space == space && w.panel == Some(panel))
                        .map(|(&id, w)| (w.placed, id))
                        .collect();
                    stack.sort();
                    if stack.len() > 1
                        && let Some(index) = stack.iter().position(|(_, id)| *id == window)
                    {
                        let next = match direction {
                            StackDirection::Next => (index + 1) % stack.len(),
                            StackDirection::Previous => (index + stack.len() - 1) % stack.len(),
                        };
                        focus = Some(stack[next].1);
                    }
                }
            }
            Event::Request(Request::FocusPanel(reference)) => {
                if let Some((_, space)) = self.focused_window()
                    && let Some((_, layout)) = self.layout_of_space(space)
                    && let Some(panel) = layout.panel(&reference)
                {
                    focus = self
                        .stacks(space, layout)
                        .get(&panel)
                        .and_then(|stack| stack.last().map(|(_, window)| *window));
                }
            }
            Event::Request(Request::LayoutNext) => {
                if let Some((_, space)) = self.focused_window()
                    && let Some((screen, _)) = self.layout_of_space(space)
                    && let Some(index) = self
                        .family_for(self.spaces[&space], screen.bounds)
                        .iter()
                        .position(|name| Some(name) == screen.layout.as_ref())
                {
                    let family = self.family_for(self.spaces[&space], screen.bounds);
                    let next = family[(index + 1) % family.len()].clone();
                    return self.handle(Event::Request(Request::LayoutUse(next)));
                }
            }
            Event::Request(Request::Swap(direction)) => {
                if let Some((window, space, panel, layout)) = self.focused_at_panel() {
                    let destination = self
                        .swap_target(space, layout, panel, direction)
                        .map(|target| (space, target))
                        .or_else(|| {
                            if !self.file.navigation.move_cross_display {
                                return None;
                            }
                            let display = self.display_toward(space, direction)?;
                            let target_space = self.screens.get(&display)?.space;
                            let (_, target_layout) = self.layout_of_space(target_space)?;
                            let target =
                                target_layout.entry_panel(&layout.panels[panel], direction)?;
                            Some((target_space, target))
                        });
                    if let Some((target_space, target)) = destination {
                        self.exchange(window, (space, panel), (target_space, target));
                        dirty.insert(space);
                        dirty.insert(target_space);
                    }
                }
            }
            Event::Request(Request::SwapPanel(reference)) => {
                if let Some((window, space, panel, layout)) = self.focused_at_panel()
                    && let Some(target) = layout.panel(&reference)
                    && target != panel
                {
                    self.exchange(window, (space, panel), (space, target));
                    dirty.insert(space);
                }
            }
            Event::Request(Request::Move(direction)) => {
                if let Some((window, space, panel, layout)) = self.focused_at_panel() {
                    if let Some(target) = layout.move_target(panel, direction) {
                        self.put(window, space, target);
                        dirty.insert(space);
                    } else if self.file.navigation.move_cross_display {
                        return self.handle(Event::Request(Request::MoveDisplay(direction)));
                    }
                }
            }
            Event::Request(Request::Focus(direction)) => {
                if let Some((_, space, panel, layout)) = self.focused_at_panel() {
                    let stacks = self.focus_stacks(space, layout);
                    let occupied = stacks.keys().copied().collect();
                    focus = layout
                        .focus_target(&occupied, panel, direction)
                        .and_then(|target| stacks[&target].last().map(|(_, w)| *w));
                    if focus.is_none() && self.file.navigation.focus_cross_display {
                        return self.handle(Event::Request(Request::FocusDisplay(direction)));
                    }
                }
            }
            Event::Request(Request::MoveDisplay(direction)) => {
                if let Some((window, space, panel, layout)) = self.focused_at_panel()
                    && let Some(target) = self.display_toward(space, direction)
                    && let Some(screen) = self.screens.get(&target)
                    && let Some((_, target_layout)) = self.layout_of_space(screen.space)
                    && let Some(entry) = target_layout.entry_panel(&layout.panels[panel], direction)
                {
                    let target_space = screen.space;
                    self.put(window, target_space, entry);
                    dirty.insert(space);
                    dirty.insert(target_space);
                }
            }
            Event::Request(Request::FocusDisplay(direction)) => {
                if let Some((_, space)) = self.focused_window() {
                    focus = self.focus_on_display(space, direction);
                }
            }
            Event::Request(Request::LayoutUse(name)) => {
                if let Some((_, space)) = self.focused_window()
                    && let Some(&display) = self.spaces.get(&space)
                    && let Some(screen) = self.screens.get(&display)
                    && self.family_for(display, screen.bounds).contains(&name)
                {
                    let previous_file = self.file.clone();
                    let previous_screens = self.screens.clone();
                    self.screens
                        .get_mut(&display)
                        .expect("known display")
                        .layout = Some(name);
                    self.remap_windows(&previous_file, &previous_screens);
                    dirty.extend(
                        self.spaces
                            .iter()
                            .filter(|(_, d)| **d == display)
                            .map(|(s, _)| *s),
                    );
                }
            }
        }
        // The application reports the focus back only after it has raised the
        // window; waiting for that report to reorder the cascade makes every
        // stack switch wait on it. The focus itself still waits for the report,
        // since the application may refuse it.
        if let Some(window) = focus
            && let Some(focused) = self.windows.get_mut(&window)
        {
            self.clock += 1;
            focused.raised = self.clock;
            dirty.insert(focused.space);
        }
        for space in dirty {
            effects.extend(self.lay_out(space));
        }
        earlier
            .into_iter()
            .chain(match focus {
                Some(window) => Some(Effect::Focus { window }),
                None if focusing => Some(Effect::NothingToFocus),
                None => None,
            })
            .chain(
                effects
                    .into_iter()
                    .map(|(window, frame)| Effect::SetFrame { window, frame }),
            )
            .collect()
    }

    /// The base panels of every managed display, in the Space it shows.
    pub fn panel_areas(&self) -> Vec<PanelArea> {
        self.screens
            .iter()
            .filter_map(|(&display, screen)| {
                let layout = self.file.layouts.get(screen.layout.as_ref()?)?;
                let all = (0..layout.panels.len()).collect();
                let areas = layout.areas(self.file.gap, screen.frame, &all);
                Some(areas.into_iter().map(move |(index, frame)| PanelArea {
                    display,
                    space: screen.space,
                    number: index + 1,
                    alias: layout.panels[index].alias.clone(),
                    frame,
                }))
            })
            .flatten()
            .collect()
    }

    /// The base panels of the managed display whose bounds contain `point`.
    pub fn panel_areas_at(&self, point: Point) -> Vec<PanelArea> {
        let display = self
            .screens
            .iter()
            .find(|(_, screen)| screen.bounds.contains(point))
            .map(|(&id, _)| id);
        self.panel_areas()
            .into_iter()
            .filter(|area| Some(area.display) == display)
            .collect()
    }

    /// The base panels of the display under `point`, each with the hotkeys
    /// that focus, move or swap into it. Those commands act on the focused
    /// window's Space, so a display without it lists no hotkeys.
    pub fn panel_hints(&self, point: Point) -> Vec<PanelHint> {
        let mut hints: Vec<PanelHint> = self
            .panel_areas_at(point)
            .into_iter()
            .map(|area| PanelHint {
                area,
                focused: false,
                focus: Vec::new(),
                moves: Vec::new(),
                swaps: Vec::new(),
            })
            .collect();
        let Some(space) = hints.first().map(|hint| hint.area.space) else {
            return hints;
        };
        let Some((_, layout)) = self.layout_of_space(space) else {
            return hints;
        };
        if self.focused_window().map(|(_, focused)| focused) != Some(space) {
            return hints;
        }
        let placed = self
            .focused_window()
            .and_then(|(window, _)| self.windows[&window].panel);
        for hint in &mut hints {
            hint.focused = placed == Some(hint.area.number - 1);
        }
        let from = self.focused_at_panel().map(|(_, _, panel, _)| panel);
        let occupied: BTreeSet<usize> = self.focus_stacks(space, layout).into_keys().collect();
        enum Lead {
            Focus,
            Move,
            Swap,
        }
        for (hotkey, request) in &self.hotkeys.bindings {
            let (target, kind) = match request {
                Request::FocusPanel(reference) => (layout.panel(reference), Lead::Focus),
                Request::Place(reference) => (layout.panel(reference), Lead::Move),
                Request::SwapPanel(reference) => (layout.panel(reference), Lead::Swap),
                Request::Focus(direction) => (
                    from.and_then(|from| layout.focus_target(&occupied, from, *direction)),
                    Lead::Focus,
                ),
                Request::Move(direction) => (
                    from.and_then(|from| layout.move_target(from, *direction)),
                    Lead::Move,
                ),
                Request::Swap(direction) => (
                    from.and_then(|from| self.swap_target(space, layout, from, *direction)),
                    Lead::Swap,
                ),
                _ => continue,
            };
            let Some(hint) = target
                .and_then(|index| hints.iter_mut().find(|hint| hint.area.number == index + 1))
            else {
                continue;
            };
            match kind {
                Lead::Focus => &mut hint.focus,
                Lead::Move => &mut hint.moves,
                Lead::Swap => &mut hint.swaps,
            }
            .push(hotkey.clone());
        }
        hints
    }

    /// The displays the display commands reach from the focused window, each
    /// once, in the order of the directions that reach it.
    pub fn display_layouts(&self) -> Vec<DisplayLayouts> {
        self.screens
            .iter()
            .map(|(&display, screen)| DisplayLayouts {
                display,
                name: screen.name.clone(),
                layout: screen.layout.clone(),
                family: self.family_for(display, screen.bounds),
            })
            .collect()
    }

    pub fn display_hints(&self) -> Vec<DisplayHint> {
        let Some((_, space)) = self.focused_window() else {
            return Vec::new();
        };
        let bound = |request: Request| {
            self.hotkeys
                .bindings
                .iter()
                .filter(|(_, bound)| **bound == request)
                .map(|(hotkey, _)| hotkey.clone())
                .collect()
        };
        let mut hints: Vec<DisplayHint> = Vec::new();
        for direction in [
            Direction::Left,
            Direction::Right,
            Direction::Up,
            Direction::Down,
        ] {
            if let Some(display) = self.display_toward(space, direction)
                && !hints.iter().any(|hint| hint.display == display)
                && let Some(target) = self.screens.get(&display)
            {
                hints.push(DisplayHint {
                    display,
                    frame: target.bounds,
                    direction,
                    focus: bound(Request::FocusDisplay(direction)),
                    moves: bound(Request::MoveDisplay(direction)),
                });
            }
        }
        hints
    }

    /// The base panel containing `point`; gaps and unmanaged displays hold
    /// none.
    pub fn panel_at(&self, point: Point) -> Option<PanelArea> {
        self.panel_areas()
            .into_iter()
            .find(|area| area.frame.contains(point))
    }

    /// The layouts display `id` switches among: those a display rule gives
    /// it, or else the built-in family for the shape of its `bounds`.
    fn family_for(&self, id: DisplayId, bounds: Rect) -> Vec<String> {
        if let Some(family) = self.families.get(&id) {
            return family.clone();
        }
        crate::DisplayShape::of(f64::from(bounds.w), f64::from(bounds.h))
            .map(|shape| shape.layouts().iter().map(|&name| name.into()).collect())
            .unwrap_or_default()
    }

    /// The layout to put in effect on display `id`: the one `kept` names
    /// while it is still in the display's family, the first of the family
    /// otherwise.
    fn layout_for(&self, id: DisplayId, bounds: Rect, kept: Option<String>) -> Option<String> {
        let family = self.family_for(id, bounds);
        match kept {
            Some(kept) if family.contains(&kept) => Some(kept),
            _ => family.first().cloned(),
        }
    }

    pub fn configure_display_rules(
        &mut self,
        rules: &crate::RulesFile,
        observations: &crate::RuleObservations,
    ) -> Result<Vec<Effect>, String> {
        self.validate_display_rules(rules)?;
        let families = rules.display_families(observations);
        let previous = self.screens.clone();
        self.families = families;
        let selections: Vec<_> = self
            .screens
            .iter()
            .map(|(&id, s)| (id, self.layout_for(id, s.bounds, s.layout.clone())))
            .collect();
        for (id, layout) in selections {
            self.screens.get_mut(&id).expect("known display").layout = layout;
        }
        self.remap_windows(&self.file.clone(), &previous);
        let spaces: Vec<_> = self.spaces.keys().copied().collect();
        Ok(spaces
            .into_iter()
            .flat_map(|space| self.lay_out(space))
            .map(|(window, frame)| Effect::SetFrame { window, frame })
            .collect())
    }

    pub fn validate_display_rules(&self, rules: &crate::RulesFile) -> Result<(), String> {
        for rule in &rules.display_rules {
            for layout in rule.layouts.iter().flatten() {
                if !self.file.layouts.contains_key(layout) {
                    return Err(format!(
                        "unknown layout `{layout}` in display policy `{}`",
                        rule.name
                    ));
                }
            }
        }
        Ok(())
    }

    fn remap_windows(&mut self, old_file: &LayoutFile, previous: &BTreeMap<DisplayId, Screen>) {
        if old_file.layouts != self.file.layouts {
            for window in self.windows.values_mut() {
                window.recall.clear();
            }
        }
        for (&display, screen) in &self.screens {
            let Some(layout) = screen
                .layout
                .as_ref()
                .and_then(|name| self.file.layouts.get(name))
            else {
                continue;
            };
            let old_screen = previous.get(&display).unwrap_or(screen);
            let old_layout = old_screen
                .layout
                .as_ref()
                .and_then(|name| old_file.layouts.get(name));
            if old_layout == Some(layout) && old_file.gap == self.file.gap {
                continue;
            }
            let old_areas = old_layout
                .map(|old| {
                    old.areas(
                        old_file.gap,
                        old_screen.frame,
                        &(0..old.panels.len()).collect(),
                    )
                })
                .unwrap_or_default();
            let names = (old_file.layouts == self.file.layouts)
                .then(|| old_screen.layout.as_ref().zip(screen.layout.as_ref()))
                .flatten();
            for (&space, _) in self.spaces.iter().filter(|(_, id)| **id == display) {
                let mut loads = vec![0usize; layout.panels.len()];
                let mut groups: BTreeMap<usize, Vec<WindowId>> = BTreeMap::new();
                for (&id, window) in self.windows.iter_mut().filter(|(_, w)| w.space == space) {
                    let Some(panel) = window.panel else {
                        continue;
                    };
                    let Some((old, new)) = names else {
                        window.recall.clear();
                        groups.entry(panel).or_default().push(id);
                        continue;
                    };
                    if window.recall.get(old) != Some(&panel) {
                        window.recall.clear();
                    }
                    window.recall.insert(old.clone(), panel);
                    match window
                        .recall
                        .get(new)
                        .filter(|&&recalled| recalled < layout.panels.len())
                    {
                        Some(&recalled) => {
                            window.panel = Some(recalled);
                            loads[recalled] += 1;
                        }
                        None => groups.entry(panel).or_default().push(id),
                    }
                }
                let mut assignments: Vec<_> = groups
                    .into_iter()
                    .map(|(panel, windows)| {
                        let mut targets = old_layout
                            .and_then(|old| old.panels.get(panel))
                            .map(|old| layout.overlap_targets(old))
                            .unwrap_or_default();
                        if targets.is_empty() {
                            let frame = old_areas
                                .get(&panel)
                                .copied()
                                .or(self.windows[&windows[0]].frame);
                            targets.push(
                                frame
                                    .and_then(|frame| {
                                        layout.panel_at_center(self.file.gap, screen.frame, frame)
                                    })
                                    .unwrap_or(0),
                            );
                        }
                        (panel, windows, targets)
                    })
                    .collect();
                assignments.sort_by_key(|(panel, _, targets)| (targets.len() != 1, *panel));
                for (_, windows, targets) in assignments {
                    let target = *targets
                        .iter()
                        .min_by_key(|&&index| {
                            let panel = &layout.panels[index];
                            let row = 2 * u64::from(panel.y) + u64::from(panel.h);
                            let column = 2 * u64::from(panel.x) + u64::from(panel.w);
                            let cross_load: usize = layout
                                .panels
                                .iter()
                                .zip(&loads)
                                .map(|(p, &load)| {
                                    usize::from(2 * u64::from(p.y) + u64::from(p.h) == row) * load
                                        + usize::from(2 * u64::from(p.x) + u64::from(p.w) == column)
                                            * load
                                })
                                .sum();
                            (loads[index], cross_load, index)
                        })
                        .expect("each group has a destination");
                    loads[target] += windows.len();
                    for window in windows {
                        let window = self.windows.get_mut(&window).expect("known window");
                        window.panel = Some(target);
                        if let Some((_, new)) = names {
                            window.recall.insert(new.clone(), target);
                        }
                    }
                }
            }
        }
    }

    fn panel_at_window_center(&self, window: WindowId, space: SpaceId) -> Option<usize> {
        let frame = self.windows.get(&window)?.frame?;
        let (screen, layout) = self.layout_of_space(space)?;
        layout.panel_at_center(self.file.gap, screen.frame, frame)
    }

    /// Puts `window` into the target panel and the front window there, if
    /// any, into the panel `window` leaves.
    fn exchange(
        &mut self,
        window: WindowId,
        (space, panel): (SpaceId, usize),
        (target_space, target): (SpaceId, usize),
    ) {
        let other = self.layout_of_space(target_space).and_then(|(_, layout)| {
            self.focus_stacks(target_space, layout)
                .get(&target)
                .and_then(|stack| stack.last().map(|(_, id)| *id))
        });
        if let Some(other) = other {
            self.put(other, space, panel);
        }
        self.put(window, target_space, target);
    }

    /// The panel a swap toward `direction` exchanges with: the nearest
    /// window seen that way, past empty panels, or else the empty neighbour.
    fn swap_target(
        &self,
        space: SpaceId,
        layout: &Layout,
        panel: usize,
        direction: Direction,
    ) -> Option<usize> {
        let occupied = self.focus_stacks(space, layout).into_keys().collect();
        layout
            .focus_target(&occupied, panel, direction)
            .or_else(|| layout.move_target(panel, direction))
    }

    fn focused_at_panel(&self) -> Option<(WindowId, SpaceId, usize, &Layout)> {
        let (window, space) = self.focused_window()?;
        let (_, layout) = self.layout_of_space(space)?;
        let panel = self.windows[&window]
            .panel
            .or_else(|| self.panel_at_window_center(window, space))?;
        (panel < layout.panels.len()).then_some((window, space, panel, layout))
    }

    /// The focused window, its Space, and its panel in the layout in effect
    /// there, when it sits in one.
    fn focused_in_panel(&self) -> Option<(WindowId, SpaceId, usize, &Layout)> {
        let (window, space) = self.focused_window()?;
        let (_, layout) = self.layout_of_space(space)?;
        let panel = self.windows[&window].panel?;
        (panel < layout.panels.len()).then_some((window, space, panel, layout))
    }

    /// Sends `window` to `panel` on `space`, in front of the windows there.
    fn put(&mut self, window: WindowId, space: SpaceId, panel: usize) {
        self.clock += 1;
        let moved = self.windows.get_mut(&window).expect("known window");
        if moved.panel.is_none() {
            moved.restore = moved.frame.map(|frame| Restore {
                space: moved.space,
                frame,
            });
        }
        moved.space = space;
        moved.panel = Some(panel);
        moved.recall.clear();
        moved.raised = self.clock;
        moved.placed = self.clock;
        if self.focused == Some(window) {
            self.note_focus(window);
        }
    }

    /// Records `window`, which has the focus, as the window last focused on
    /// the display it is now on.
    fn note_focus(&mut self, window: WindowId) {
        if let Some(focused) = self.windows.get(&window)
            && let Some(&display) = self.spaces.get(&focused.space)
        {
            self.last_focused.insert(display, window);
        }
    }

    fn focus_on_display(&self, space: SpaceId, direction: Direction) -> Option<WindowId> {
        let target = self.display_toward(space, direction)?;
        let shown = self.screens.get(&target)?.space;
        if let Some(&last) = self.last_focused.get(&target)
            && self
                .windows
                .get(&last)
                .is_some_and(|window| window.space == shown)
        {
            return Some(last);
        }
        self.windows
            .iter()
            .filter(|(_, window)| window.space == shown)
            .max_by_key(|(id, window)| (window.raised, **id))
            .map(|(&id, _)| id)
    }

    /// The managed display next to the one showing `space`, in `direction`.
    fn display_toward(&self, space: SpaceId, direction: Direction) -> Option<DisplayId> {
        let from = *self.spaces.get(&space)?;
        let bounds: BTreeMap<DisplayId, Bounds> = self
            .screens
            .iter()
            .filter(|(id, screen)| **id == from || screen.layout.is_some())
            .map(|(id, screen)| (*id, screen.frame.into()))
            .collect();
        nearest(&bounds, from, direction, true)
    }

    /// The windows in each panel of `space` that `layout` has, from back to
    /// front.
    fn stacks(&self, space: SpaceId, layout: &Layout) -> BTreeMap<usize, Vec<(u64, WindowId)>> {
        let mut stacks: BTreeMap<usize, Vec<(u64, WindowId)>> = BTreeMap::new();
        for (&id, window) in &self.windows {
            if window.space == space
                && let Some(panel) = window.panel
                && panel < layout.panels.len()
            {
                stacks.entry(panel).or_default().push((window.raised, id));
            }
        }
        for stack in stacks.values_mut() {
            stack.sort();
        }
        stacks
    }

    fn focus_stacks(
        &self,
        space: SpaceId,
        layout: &Layout,
    ) -> BTreeMap<usize, Vec<(u64, WindowId)>> {
        let mut stacks = self.stacks(space, layout);
        if let Some((screen, _)) = self.layout_of_space(space) {
            for (&id, window) in &self.windows {
                if window.space == space
                    && window.panel.is_none()
                    && let Some(frame) = window.frame
                    && let Some(panel) = layout.panel_at_center(self.file.gap, screen.frame, frame)
                {
                    stacks.entry(panel).or_default().push((window.raised, id));
                }
            }
        }
        for stack in stacks.values_mut() {
            stack.sort();
        }
        stacks
    }

    fn focused_window(&self) -> Option<(WindowId, SpaceId)> {
        let window = self.focused?;
        Some((window, self.windows.get(&window)?.space))
    }

    fn layout_of_space(&self, space: SpaceId) -> Option<(&Screen, &Layout)> {
        let screen = self.screens.get(self.spaces.get(&space)?)?;
        let layout = self.file.layouts.get(screen.layout.as_ref()?)?;
        Some((screen, layout))
    }

    fn layout_frames(&self, space: SpaceId) -> Vec<(WindowId, Rect)> {
        let Some((screen, layout)) = self.layout_of_space(space) else {
            return Vec::new();
        };
        let stacks = self.stacks(space, layout);
        let occupied: BTreeSet<usize> = stacks.keys().copied().collect();
        let areas = layout.areas(self.file.gap, screen.frame, &occupied);
        let mut changed = Vec::new();
        for (panel, stack) in stacks {
            let Some(&area) = areas.get(&panel) else {
                continue;
            };
            let frames = self.file.stack.cascade(area, stack.len());
            for ((_, window), frame) in stack.into_iter().zip(frames) {
                changed.push((window, frame));
            }
        }
        changed
    }

    /// The new frames of the windows in `space` whose frame changed.
    fn lay_out(&mut self, space: SpaceId) -> Vec<(WindowId, Rect)> {
        if self.paused {
            return Vec::new();
        }
        let mut changed = Vec::new();
        for (window, frame) in self.layout_frames(space) {
            // Left unrecorded, so the frame is sent once the drag ends.
            if self.windows[&window].drag.is_none() && self.frames.get(&window) != Some(&frame) {
                self.frames.insert(window, frame);
                changed.push((window, frame));
            }
        }
        changed
    }
}

#[cfg(test)]
mod tests;
