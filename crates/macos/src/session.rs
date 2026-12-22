use std::cell::RefCell;
use std::collections::BTreeMap;
use std::ptr::NonNull;
use std::rc::{Rc, Weak};

use block2::RcBlock;
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_app_kit::{
    NSApplicationActivationPolicy, NSRunningApplication, NSWorkspace,
    NSWorkspaceActiveSpaceDidChangeNotification, NSWorkspaceApplicationKey,
    NSWorkspaceDidActivateApplicationNotification, NSWorkspaceDidLaunchApplicationNotification,
    NSWorkspaceDidTerminateApplicationNotification,
};
use objc2_foundation::{NSNotification, NSNotificationName, NSObjectProtocol, NSTimer};
use paneleter_core::{
    DisplayId, DisplayInfo, Effect, Event, Hotkey, HotkeyFile, LayoutFile, Point, Rect, Request,
    SpaceId, State, WindowId,
};

use crate::indicators::{BorderTarget, Indicators};
use crate::panel_overlay::PanelOverlay;
use crate::spaces::{window_number, window_spaces};
use crate::window_info::on_screen_windows;
use crate::{
    Change, DisplayWatch, HotkeyError, Hotkeys, Input, InputWatch, Observer, OwnFrames, Window,
    activate, application_windows, applications, displays, focused_window, focused_window_within,
    frontmost_application, shown_space, window_space,
};

/// The core's state wired to the desktop: window changes become events,
/// and the effects the core returns are carried out on the windows.
pub struct Session {
    state: State,
    display_rules: paneleter_core::RulesFile,
    displays: Vec<DisplayInfo>,
    windows: Vec<Known>,
    next_id: u64,
    own: OwnFrames<WindowId>,
    observers: BTreeMap<i32, Observer>,
    this: Weak<RefCell<Session>>,
    tokens: Vec<Retained<ProtocolObject<dyn NSObjectProtocol>>>,
    display_watch: Option<DisplayWatch>,
    hotkeys: Option<Hotkeys>,
    /// The hotkey file last used, to bind again when the keys move.
    hotkey_file: Option<HotkeyFile>,
    hotkeys_suspended: bool,
    mtm: MainThreadMarker,
    indicators: Option<Indicators>,
    indicator_timer: Option<Retained<NSTimer>>,
    pending_snapshot: Option<paneleter_core::Snapshot>,
    input: Option<InputWatch>,
    activation: paneleter_core::ActivationKey,
    pointer_down: bool,
    /// Where the pointer last was during a drag.
    pointer_at: Option<Point>,
    activation_held: bool,
    /// The window paneleter itself moves with the pointer, grabbed anywhere
    /// with the activation key held.
    grab: Option<Grab>,
    overlay: PanelOverlay,
    /// The windows reported as dragged since the pointer button went down.
    dragging: Vec<WindowId>,
}

struct Known {
    id: WindowId,
    window: Window,
    space: SpaceId,
    number: Option<u32>,
    /// The frame last seen, to tell a move from a resize that also moves.
    frame: Option<Rect>,
}

struct Grab {
    window: WindowId,
    /// The window frame when the pointer was pressed.
    origin: Rect,
    /// Where the pointer was pressed.
    start: Point,
    /// The frame the window has after the last move, once it has moved.
    frame: Option<Rect>,
}

impl Session {
    /// Starts managing the desktop with `file`. Windows already open are
    /// left where they are until a command places them.
    pub fn start(
        file: LayoutFile,
        mtm: MainThreadMarker,
        indicators: bool,
        borders: paneleter_core::BorderConfig,
        overlay: paneleter_core::OverlayConfig,
        activation: &paneleter_core::ActivationKey,
    ) -> Rc<RefCell<Session>> {
        let session = Rc::new_cyclic(|this| {
            RefCell::new(Session {
                state: State::new(file),
                display_rules: paneleter_core::RulesFile::default(),
                displays: displays(mtm),
                windows: Vec::new(),
                next_id: 1,
                own: OwnFrames::default(),
                observers: BTreeMap::new(),
                this: this.clone(),
                tokens: Vec::new(),
                display_watch: None,
                hotkeys: None,
                hotkey_file: None,
                hotkeys_suspended: false,
                mtm,
                indicators: indicators.then(|| Indicators::new(mtm, borders.clone())),
                indicator_timer: None,
                pending_snapshot: None,
                input: None,
                activation: activation.clone(),
                pointer_down: false,
                pointer_at: None,
                activation_held: false,
                grab: None,
                overlay: PanelOverlay::new(mtm, overlay),
                dragging: Vec::new(),
            })
        });
        {
            let mut this = session.borrow_mut();
            let displays = this.displays.clone();
            this.handle(Event::DisplaysChanged(displays));
            for app in applications() {
                this.adopt(app.pid);
            }
            if let Some(pid) = frontmost_application() {
                this.activated(pid);
            }
            this.tokens = workspace_observers(&session);
            this.time_indicators();
            this.watch_input();
            let weak = Rc::downgrade(&session);
            this.display_watch = DisplayWatch::new(move || {
                if let Some(session) = weak.upgrade()
                    && let Ok(mut session) = session.try_borrow_mut()
                {
                    session.displays_changed();
                }
            });
        }
        session
    }

    /// Uses changed daemon settings in place of those it started with or last
    /// took. The hotkey file has to be given again when the activation key
    /// changes, since its bindings resolve `mod` through it.
    pub fn use_settings(
        &mut self,
        indicators: bool,
        borders: paneleter_core::BorderConfig,
        overlay: paneleter_core::OverlayConfig,
        activation: &paneleter_core::ActivationKey,
    ) {
        if let Some(previous) = &mut self.indicators {
            previous.sync(Vec::new());
        }
        self.indicators = indicators.then(|| Indicators::new(self.mtm, borders));
        self.time_indicators();
        self.overlay.hide();
        self.overlay = PanelOverlay::new(self.mtm, overlay);
        if &self.activation != activation {
            self.activation = activation.clone();
            self.activation_held = false;
            self.grab = None;
            if !self.state.is_paused() {
                self.watch_input();
            }
        }
        self.sync_indicators();
    }

    fn time_indicators(&mut self) {
        if let Some(timer) = self.indicator_timer.take() {
            timer.invalidate();
        }
        if !self
            .indicators
            .as_ref()
            .is_some_and(Indicators::borders_enabled)
        {
            return;
        }
        let weak = self.this.clone();
        let block = RcBlock::new(move |_: NonNull<NSTimer>| {
            if let Some(session) = weak.upgrade()
                && let Ok(mut session) = session.try_borrow_mut()
            {
                session.sync_indicators();
            }
        });
        // SAFETY: the timer and its callback stay on the main thread.
        self.indicator_timer = Some(unsafe {
            NSTimer::scheduledTimerWithTimeInterval_repeats_block(0.15, true, &block)
        });
    }

    /// Binds the hotkeys of `file` in place of those bound before, and
    /// returns the ones left unbound with the reason.
    pub fn use_hotkeys(&mut self, file: HotkeyFile) -> Vec<(Hotkey, HotkeyError)> {
        if self.hotkeys.is_none() {
            let this = self.this.clone();
            self.hotkeys = Hotkeys::new(self.mtm, move |hotkey| {
                if let Some(session) = this.upgrade()
                    && let Ok(mut session) = session.try_borrow_mut()
                {
                    session.catch_up_focus();
                    session.handle(Event::HotkeyPressed(hotkey));
                }
            });
        }
        self.hotkey_file = Some(file.clone());
        let rejected = self.bind_hotkeys();
        self.handle(Event::HotkeyFileChanged(file));
        rejected
    }

    /// Binds the hotkeys in use again, as after the keyboard layout changed,
    /// and returns the ones left unbound with the reason.
    pub fn rebind_hotkeys(&mut self) -> Vec<(Hotkey, HotkeyError)> {
        self.bind_hotkeys()
    }

    fn bind_hotkeys(&mut self) -> Vec<(Hotkey, HotkeyError)> {
        let Some(file) = &self.hotkey_file else {
            return Vec::new();
        };
        let paused = self.state.is_paused() || self.hotkeys_suspended;
        let hotkeys = file.bindings.keys().filter(|_| !paused).cloned();
        match &mut self.hotkeys {
            Some(bound) => bound.bind(hotkeys),
            None => hotkeys
                .map(|hotkey| (hotkey, HotkeyError::Unavailable))
                .collect(),
        }
    }

    /// Lays out the desktop by `file` in place of the layout file used before.
    pub fn use_layouts(&mut self, file: LayoutFile) {
        let candidate = State::new(file.clone());
        if let Err(problem) = candidate.validate_display_rules(&self.display_rules) {
            tracing::warn!(%problem, "kept layout definitions referenced by display policies");
            return;
        }
        self.handle(Event::LayoutFileChanged(file));
    }

    pub fn use_display_rules(&mut self, rules: &paneleter_core::RulesFile) -> Result<(), String> {
        let observations = self.rule_observations();
        let effects = self.state.configure_display_rules(rules, &observations)?;
        self.display_rules = rules.clone();
        for effect in effects {
            self.apply(effect);
        }
        self.sync_indicators();
        Ok(())
    }

    /// Carries out a command, as the CLI asks.
    pub fn request(&mut self, request: Request) {
        self.handle(Event::Request(request));
    }

    pub fn is_paused(&self) -> bool {
        self.state.is_paused()
    }

    /// Stops moving windows and hands the hotkeys, the activation key and the
    /// pointer back to applications until [`Session::resume`].
    pub fn pause(&mut self) {
        self.state.pause();
        self.input = None;
        self.pointer_down = false;
        self.pointer_at = None;
        self.activation_held = false;
        self.grab = None;
        self.dragging.clear();
        self.bind_hotkeys();
        self.overlay.hide();
        self.sync_indicators();
        tracing::info!("paused");
    }

    /// Takes up window management again and puts windows back into their
    /// panels.
    pub fn resume(&mut self) {
        if !self.state.is_paused() {
            return;
        }
        for effect in self.state.resume() {
            self.apply(effect);
        }
        self.watch_input();
        for (hotkey, error) in self.bind_hotkeys() {
            tracing::warn!(%hotkey, %error, "a hotkey is left unbound");
        }
        self.sync_indicators();
        tracing::info!("resumed");
    }

    fn watch_input(&mut self) {
        let weak = self.this.clone();
        self.input = InputWatch::new(&self.activation, move |input| {
            weak.upgrade()
                .and_then(|session| Some(session.try_borrow_mut().ok()?.input(input)))
                .unwrap_or(false)
        });
        if self.input.is_none() {
            tracing::warn!(
                "cannot watch the pointer and keyboard; panel discovery and drag placement are unavailable"
            );
        }
    }

    /// The connected displays with the layout each one uses.
    pub fn display_layouts(&self) -> Vec<paneleter_core::DisplayLayouts> {
        self.state.display_layouts()
    }

    /// Unbinds the hotkeys while `suspended`, as while the settings window
    /// records a new one, and binds them again afterwards.
    pub fn suspend_hotkeys(&mut self, suspended: bool) {
        self.hotkeys_suspended = suspended;
        for (hotkey, error) in self.bind_hotkeys() {
            tracing::warn!(%hotkey, %error, "a hotkey is left unbound");
        }
    }

    /// What rules see of the connected displays and the open windows.
    pub fn rule_observations(&self) -> paneleter_core::RuleObservations {
        use paneleter_core::{AttributeValue, ObservedWindow, RuleObservations};
        let windows = self
            .windows
            .iter()
            .map(|known| {
                let mut attributes = known.window.rule_attributes();
                let app = NSRunningApplication::runningApplicationWithProcessIdentifier(
                    known.window.pid(),
                );
                attributes.insert(
                    "application.process_id".into(),
                    AttributeValue::Number(known.window.pid().into()),
                );
                if let Some(number) = known.number {
                    attributes.insert(
                        "identifier".into(),
                        AttributeValue::String(number.to_string()),
                    );
                }
                if let Some(app) = app {
                    if let Some(name) = app.localizedName() {
                        attributes.insert(
                            "application.name".into(),
                            AttributeValue::String(name.to_string()),
                        );
                    }
                    if let Some(identifier) = app.bundleIdentifier() {
                        attributes.insert(
                            "application.identifier".into(),
                            AttributeValue::String(identifier.to_string()),
                        );
                    }
                    attributes.insert(
                        "metadata.macos.hidden".into(),
                        AttributeValue::Bool(app.isHidden()),
                    );
                }
                ObservedWindow {
                    id: known.id,
                    attributes,
                }
            })
            .collect();
        RuleObservations {
            displays: crate::displays::rule_displays(&self.displays, self.mtm),
            windows,
        }
    }

    pub fn snapshot(&self) -> paneleter_core::Snapshot {
        use paneleter_core::{AttributeValue, WindowIdentity};
        let observations = self.rule_observations();
        let identities: Vec<_> = observations
            .windows
            .iter()
            .filter_map(|window| {
                let string = |key| {
                    window.attributes.get(key).and_then(|value| {
                        if let AttributeValue::String(value) = value {
                            Some(value.clone())
                        } else {
                            None
                        }
                    })
                };
                let AttributeValue::Number(pid) =
                    window.attributes.get("application.process_id")?
                else {
                    return None;
                };
                Some((
                    window.id,
                    WindowIdentity {
                        app: string("application.name").unwrap_or_default(),
                        bundle_id: string("application.identifier"),
                        pid: *pid as u32,
                        number: string("identifier").and_then(|value| value.parse().ok()),
                        title: string("title").unwrap_or_default(),
                    },
                ))
            })
            .collect();
        let mut current = self.state.snapshot_observed(&identities, &observations);
        if let Some(pending) = &self.pending_snapshot {
            let mut pending = pending.unobserved(&observations);
            let owners = crate::window_info::window_owners();
            pending.windows.retain(|saved| {
                let Some(app) = NSRunningApplication::runningApplicationWithProcessIdentifier(
                    saved.identity.pid as i32,
                ) else {
                    return false;
                };
                if app.isTerminated() {
                    return false;
                }
                if let Some(bundle) = &saved.identity.bundle_id
                    && app
                        .bundleIdentifier()
                        .is_none_or(|value| value.to_string() != *bundle)
                {
                    return false;
                }
                saved.identity.number.is_none_or(|number| {
                    owners
                        .as_ref()
                        .is_none_or(|owners| owners.get(&number) == Some(&saved.identity.pid))
                })
            });
            if !pending.windows.is_empty() {
                pending.merge_into(&mut current);
            }
        }
        current
    }

    pub fn restore_snapshot(
        &mut self,
        snapshot: &paneleter_core::Snapshot,
    ) -> paneleter_core::RecoveryOutcome {
        let pending = snapshot.unobserved(&self.rule_observations());
        self.pending_snapshot = (!pending.windows.is_empty()).then_some(pending);
        self.apply_rules(&snapshot.to_rules())
    }

    fn restore_discovered_windows(&mut self) {
        let Some(pending) = self.pending_snapshot.take() else {
            return;
        };
        let observations = self.rule_observations();
        let remaining = pending.unobserved(&observations);
        let mut discovered = pending.clone();
        discovered
            .windows
            .retain(|saved| !remaining.windows.contains(saved));
        self.pending_snapshot = (!remaining.windows.is_empty()).then_some(remaining);
        if !discovered.windows.is_empty() {
            let mut rules = discovered.to_rules();
            // A late discovery must not undo a layout the user has since chosen.
            for display in &mut rules.display_rules {
                display.layout = None;
            }
            let outcome = self.apply_rules(&rules);
            tracing::info!(
                applied = outcome.applied,
                skipped = outcome.skipped,
                "restored discovered snapshot windows"
            );
        }
    }

    pub fn apply_rules(
        &mut self,
        rules: &paneleter_core::RulesFile,
    ) -> paneleter_core::RecoveryOutcome {
        let observations = self.rule_observations();
        let mut outcome = self.state.apply_rules_observed(rules, &observations);
        for effect in std::mem::take(&mut outcome.effects) {
            self.apply(effect);
        }
        self.sync_indicators();
        outcome
    }

    fn handle(&mut self, event: Event) {
        if let Event::WindowOpened { space, .. } | Event::WindowSpaceChanged { space, .. } = &event
        {
            // Discovery is not a Space switch: hidden memberships must survive
            // startup even before that Space is ever shown by this session.
            let display = crate::display_of_space(*space);
            for effect in self.state.handle(Event::SpaceDiscovered {
                display,
                space: *space,
            }) {
                self.apply(effect);
            }
        }
        tracing::debug!(?event, "handling");
        let before = if matches!(&event, Event::Request(_) | Event::HotkeyPressed(_)) {
            self.state
                .window_statuses()
                .into_iter()
                .find(|status| status.focused)
        } else {
            None
        };
        for effect in self.state.handle(event) {
            tracing::debug!(?effect, "applying");
            self.apply(effect);
        }
        self.sync_indicators();
        self.refresh_overlay();
        if let Some(before) = before
            && let Some(after) = self
                .state
                .window_statuses()
                .into_iter()
                .find(|status| status.window == before.window)
            && before.panel != after.panel
            && let Some(frame) = self
                .windows
                .iter()
                .find(|known| known.id == before.window)
                .and_then(|known| known.window.frame())
            && let Some(indicators) = &mut self.indicators
        {
            indicators.show_feedback(frame, after.panel);
        }
    }

    fn sync_indicators(&mut self) {
        if !self
            .indicators
            .as_ref()
            .is_some_and(Indicators::borders_enabled)
        {
            return;
        }
        let statuses = self.state.window_statuses();
        if self.state.is_paused()
            || !statuses
                .iter()
                .any(|status| status.panel.is_some() && status.shown)
        {
            self.indicators
                .as_mut()
                .expect("indicators enabled")
                .sync(Vec::new());
            return;
        }
        let windows = on_screen_windows();
        let bounds: Vec<_> = self.displays.iter().map(|display| display.bounds).collect();
        if windows.iter().any(|window| {
            crate::indicator_geometry::overview_visible(
                &window.owner,
                window.layer,
                window.alpha,
                window.frame,
                &bounds,
            )
        }) {
            self.indicators
                .as_mut()
                .expect("indicators enabled")
                .sync(Vec::new());
            return;
        }
        let targets = windows
            .into_iter()
            .filter_map(|server| {
                let known = self
                    .windows
                    .iter()
                    .find(|known| known.number == Some(server.number))?;
                let status = statuses.iter().find(|status| {
                    status.window == known.id && status.panel.is_some() && status.shown
                })?;
                let frame = self.state.placement_frame(known.id, server.frame)?;
                Some(BorderTarget {
                    window: known.id,
                    number: server.number,
                    frame,
                    focused: status.focused,
                    level: server.layer,
                })
            })
            .collect();
        self.indicators
            .as_mut()
            .expect("indicators enabled")
            .sync(targets);
    }

    fn apply(&mut self, effect: Effect) {
        match effect {
            Effect::SetFrame { window, frame } => self.set_frame(window, frame, true),
            Effect::Focus { window } => {
                if let Some(known) = self.windows.iter().find(|k| k.id == window) {
                    known.window.raise();
                    activate(known.window.pid());
                }
            }
            Effect::NothingToFocus => {
                let anchor = self
                    .state
                    .window_statuses()
                    .into_iter()
                    .find(|status| status.focused)
                    .and_then(|status| self.windows.iter().find(|k| k.id == status.window))
                    .and_then(|known| known.window.frame())
                    .map(|frame| Point {
                        x: frame.x + frame.w / 2,
                        y: frame.y + frame.h / 2,
                    })
                    .or(self.pointer_at);
                let frame = self
                    .displays
                    .iter()
                    .find(|display| anchor.is_some_and(|point| display.bounds.contains(point)))
                    .or(self.displays.first())
                    .map(|display| display.frame);
                if let (Some(frame), Some(indicators)) = (frame, &mut self.indicators) {
                    indicators.show_message(frame, "No window to focus");
                }
            }
        }
    }

    fn set_frame(&mut self, window: WindowId, frame: Rect, retry: bool) {
        let Some(index) = self.windows.iter().position(|k| k.id == window) else {
            return;
        };
        let native = &self.windows[index].window;
        let mut transitioning = false;
        let (applied, space) = crate::frame_application::apply_and_observe_space(
            self.windows[index].space,
            || native.set_frame(frame),
            |applied| {
                let spaces = window_spaces(native)?;
                let observation = crate::space_key::observe_window_space(
                    &spaces,
                    &self.displays,
                    applied.or_else(|| native.frame()),
                );
                transitioning = matches!(
                    observation,
                    crate::space_key::WindowSpaceObservation::Transitioning
                );
                observation.confirmed()
            },
        );
        match applied {
            Some(applied) => {
                if applied != frame {
                    tracing::warn!(?window, requested = ?frame, ?applied, "the requested frame was not fully applied");
                }
                self.own.record(window, applied);
                self.windows[index].frame = Some(applied);
                self.handle(Event::WindowFrameObserved {
                    window,
                    frame: applied,
                });
            }
            None => tracing::debug!(?window, ?frame, "the window refused a frame"),
        }
        if !transitioning {
            self.windows[index].space = space;
            if self.state.window_space(window) != Some(space) {
                self.handle(Event::WindowSpaceChanged { window, space });
            }
        }
        if retry
            && let Some(retry) =
                crate::frame_application::FrameRetry::new(frame, applied, transitioning)
        {
            self.retry_frame(window, retry);
        }
    }

    fn retry_frame(&self, window: WindowId, retry: crate::frame_application::FrameRetry) {
        let weak = self.this.clone();
        let block = RcBlock::new(move |_: NonNull<NSTimer>| {
            let Some(session) = weak.upgrade() else {
                return;
            };
            let Ok(mut session) = session.try_borrow_mut() else {
                return;
            };
            if session.pointer_down {
                return;
            }
            let current = session
                .windows
                .iter()
                .find(|known| known.id == window)
                .and_then(|known| known.window.frame());
            let placement = session.state.placement_frame(window, retry.requested());
            tracing::debug!(
                ?window,
                ?current,
                ?placement,
                "checking deferred frame application"
            );
            if let Some(frame) = retry.target(current, placement) {
                session.set_frame(window, frame, false);
            }
        });
        // Native Space membership and screen size limits can lag behind AX
        // geometry. Never block the event loop or retry indefinitely.
        // SAFETY: the timer and its callback stay on the main thread.
        unsafe {
            NSTimer::scheduledTimerWithTimeInterval_repeats_block(0.15, false, &block);
        }
    }

    /// Observes the application running as `pid` and takes in its windows.
    fn adopt(&mut self, pid: i32) {
        if self.observers.contains_key(&pid) {
            return;
        }
        let this = self.this.clone();
        let observer = Observer::new(pid, move |change, window| {
            // Only a notification delivered while the session is carrying out
            // an effect finds it borrowed; it is dropped rather than handled
            // reentrantly.
            if let Some(session) = this.upgrade()
                && let Ok(mut session) = session.try_borrow_mut()
            {
                session.changed(change, window);
            }
        });
        let Some(observer) = observer else {
            tracing::debug!(pid, "the application cannot be observed");
            return;
        };
        self.observers.insert(pid, observer);
        for window in application_windows(pid) {
            self.open(window);
        }
    }

    fn changed(&mut self, change: Change, window: Window) {
        match change {
            Change::Created => self.open(window),
            Change::Destroyed => {
                if let Some(id) = self.id_of(&window) {
                    self.close(id);
                }
            }
            Change::Moved | Change::Resized => self.moved(&window),
            Change::Focused => self.focused(window),
        }
    }

    fn open(&mut self, window: Window) {
        if self.id_of(&window).is_some() || !window.is_standard() {
            return;
        }
        if let Some(observer) = self.observers.get(&window.pid())
            && let Err(code) = observer.watch(&window)
        {
            tracing::debug!(code, "a window cannot be watched for closing");
        }
        let id = WindowId(self.next_id);
        self.next_id += 1;
        let frame = window.frame();
        let space = self.space_of(&window, frame);
        let number = window_number(&window);
        self.windows.push(Known {
            id,
            window,
            space,
            number,
            frame,
        });
        self.handle(Event::WindowOpened { window: id, space });
        if let Some(frame) = frame {
            self.handle(Event::WindowFrameObserved { window: id, frame });
        }
        self.restore_discovered_windows();
    }

    fn close(&mut self, id: WindowId) {
        self.windows.retain(|known| known.id != id);
        self.dragging.retain(|dragged| *dragged != id);
        if self.grab.as_ref().is_some_and(|grab| grab.window == id) {
            self.grab = None;
        }
        self.own.forget(&id);
        self.handle(Event::WindowClosed { window: id });
    }

    fn moved(&mut self, window: &Window) {
        let Some(index) = self.windows.iter().position(|k| k.window == *window) else {
            return;
        };
        let Some(frame) = window.frame() else {
            return;
        };
        let id = self.windows[index].id;
        let previous = self.windows[index].frame.replace(frame);
        if self.own.is_own(&id, frame) {
            return;
        }
        // A move that keeps the size while the pointer button is down is the
        // user dragging the window, whose release the core holds until the
        // button comes up. Resizing from a left or top edge moves the window
        // too, and stays an ordinary manual change.
        let same_size = previous.is_some_and(|p| (p.w, p.h) == (frame.w, frame.h));
        if self.pointer_down && same_size && !self.dragging.contains(&id) {
            self.dragging.push(id);
            self.handle(Event::WindowDragStarted { window: id });
        }
        // The move is reported first, so the core does not send the window
        // into a panel on the Space the user dragged it to.
        self.handle(Event::WindowMoved { window: id, frame });
        let space = self.space_of(window, Some(frame));
        if space != self.windows[index].space {
            self.windows[index].space = space;
            self.handle(Event::WindowSpaceChanged { window: id, space });
        }
    }

    /// Answers whether the input is paneleter's alone.
    fn input(&mut self, input: Input) -> bool {
        let consumed = match input {
            Input::Moved(point) => {
                self.pointer_at = Some(point);
                false
            }
            Input::Activation(held, point) => {
                self.activation_held = held;
                self.pointer_at = Some(point);
                false
            }
            Input::Pressed(point) => {
                self.pointer_down = true;
                self.pointer_at = Some(point);
                self.activation_held && self.grab(point)
            }
            Input::Dragged(point) => {
                self.pointer_at = Some(point);
                self.follow(point)
            }
            Input::Released(point) => {
                self.pointer_down = false;
                self.pointer_at = Some(point);
                let grabbed = self.release_grab(point);
                for window in std::mem::take(&mut self.dragging) {
                    self.handle(if self.activation_held {
                        Event::WindowDropped { window, point }
                    } else {
                        Event::WindowDragEnded { window }
                    });
                }
                grabbed
            }
        };
        self.refresh_overlay();
        consumed
    }

    /// Takes hold of the managed window frontmost under `point`, so the
    /// pointer moves it wherever it was pressed.
    fn grab(&mut self, point: Point) -> bool {
        let stacked: Vec<_> = on_screen_windows()
            .into_iter()
            .map(|server| crate::grab_target::Stacked {
                number: server.number,
                pid: server.pid,
                layer: server.layer,
                alpha: server.alpha,
                frame: server.frame,
            })
            .collect();
        let displays: Vec<Rect> = self.displays.iter().map(|display| display.bounds).collect();
        let Some(number) =
            crate::grab_target::grab_target(&stacked, point, std::process::id(), &displays)
        else {
            tracing::debug!(?point, "nothing to grab under the pointer");
            return false;
        };
        let Some(known) = self.windows.iter().find(|k| k.number == Some(number)) else {
            return false;
        };
        let Some(origin) = known.window.frame() else {
            return false;
        };
        let id = known.id;
        known.window.raise();
        activate(known.window.pid());
        self.grab = Some(Grab {
            window: id,
            origin,
            start: point,
            frame: None,
        });
        self.handle(Event::WindowDragStarted { window: id });
        true
    }

    fn follow(&mut self, point: Point) -> bool {
        let Some(grab) = &mut self.grab else {
            return false;
        };
        let Some(known) = self.windows.iter_mut().find(|k| k.id == grab.window) else {
            self.grab = None;
            return false;
        };
        let x = grab.origin.x + point.x - grab.start.x;
        let y = grab.origin.y + point.y - grab.start.y;
        if let Some(applied) = known.window.move_to(x, y) {
            grab.frame = Some(applied);
            self.own.record(grab.window, applied);
            known.frame = Some(applied);
        }
        true
    }

    /// Ends the grab. The core never saw the grabbed window move, since
    /// paneleter moved it, so the final frame and Space are reported first:
    /// a drop with no panel under the pointer then releases the window as a
    /// manual move does.
    fn release_grab(&mut self, point: Point) -> bool {
        let Some(grab) = self.grab.take() else {
            return false;
        };
        let window = grab.window;
        if let Some(frame) = grab.frame {
            self.handle(Event::WindowMoved { window, frame });
            if let Some(index) = self.windows.iter().position(|k| k.id == window) {
                let space = self.space_of(&self.windows[index].window.clone(), Some(frame));
                if space != self.windows[index].space {
                    self.windows[index].space = space;
                    self.handle(Event::WindowSpaceChanged { window, space });
                }
            }
        }
        self.handle(if grab.frame.is_some() && self.activation_held {
            Event::WindowDropped { window, point }
        } else {
            Event::WindowDragEnded { window }
        });
        true
    }

    fn refresh_overlay(&mut self) {
        let Some(point) = self.pointer_at.filter(|_| self.activation_held) else {
            self.overlay.hide();
            return;
        };
        let dragging = self.grab.is_some() || !self.dragging.is_empty();
        let target = dragging.then(|| self.state.panel_at(point)).flatten();
        let panels = self.state.panel_hints(point);
        let here = panels.first().map(|hint| hint.area.display);
        self.overlay.show(
            panels,
            self.state
                .display_hints()
                .into_iter()
                .filter(|hint| Some(hint.display) != here)
                .collect(),
            target.as_ref(),
        );
    }

    fn focused(&mut self, window: Window) {
        // Finder, at least, names the application instead of the window in a
        // focused-window notification; taken as an unmanaged window, it would
        // drop the focus the window just got.
        if window.is_window() {
            self.take_focus(window);
        } else {
            self.focus_of(window.pid());
        }
    }

    fn take_focus(&mut self, window: Window) {
        self.open(window.clone());
        match self.id_of(&window) {
            Some(id) => self.handle(Event::WindowFocused { window: id }),
            None => self.handle(Event::UnmanagedFocused),
        }
    }

    fn launched(&mut self, pid: i32) {
        self.adopt(pid);
    }

    fn terminated(&mut self, pid: i32) {
        self.observers.remove(&pid);
        let gone: Vec<WindowId> = self
            .windows
            .iter()
            .filter(|known| known.window.pid() == pid)
            .map(|known| known.id)
            .collect();
        for id in gone {
            self.close(id);
        }
    }

    fn activated(&mut self, pid: i32) {
        self.adopt(pid);
        self.focus_of(pid);
    }

    /// Reads the focused window of the frontmost application again. Some
    /// applications report no focus change when the user switches between
    /// their own windows, and the application stays active, so without this
    /// a hotkey would act on the window of that application focused before.
    fn catch_up_focus(&mut self) {
        let Some(pid) = frontmost_application() else {
            return;
        };
        self.adopt(pid);
        // A hotkey usually includes the activation key, and while it is held
        // the tap that withholds pointer input is on: waiting out the system's timeout on
        // an application that does not answer would stall every application.
        let focused = match focused_window_within(pid, 0.25) {
            Ok(window) => {
                self.open(window.clone());
                self.id_of(&window)
            }
            Err(error) if error.is_no_value() => None,
            // A busy application can fail to answer; the focus known so far
            // is a better guess than none.
            Err(error) => {
                tracing::debug!(pid, %error, "focus left as known");
                return;
            }
        };
        let known = self
            .state
            .window_statuses()
            .into_iter()
            .find(|status| status.focused)
            .map(|status| status.window);
        if focused != known {
            self.handle(match focused {
                Some(window) => Event::WindowFocused { window },
                None => Event::UnmanagedFocused,
            });
        }
    }

    /// Takes the focused window of the application running as `pid`.
    fn focus_of(&mut self, pid: i32) {
        match focused_window(pid) {
            Ok(window) => self.take_focus(window),
            Err(error) => {
                tracing::debug!(pid, %error, "no focused window");
                self.handle(Event::UnmanagedFocused);
            }
        }
    }

    fn displays_changed(&mut self) {
        self.displays = displays(self.mtm);
        let displays = self.displays.clone();
        self.handle(Event::DisplaysChanged(displays));
        let rules = self.display_rules.clone();
        if let Err(problem) = self.use_display_rules(&rules) {
            tracing::warn!(%problem,"could not refresh display policies");
        }
    }

    fn id_of(&self, window: &Window) -> Option<WindowId> {
        self.windows
            .iter()
            .find(|known| known.window == *window)
            .map(|known| known.id)
    }

    /// The Space of the display holding the centre of `frame`, or of the
    /// first display when it lies on none. Each display counts as showing
    /// one Space, as `displays` reports them.
    /// The Space `window` is on, as the window server reports it, or else
    /// the one shown where its frame lies.
    fn space_of(&self, window: &Window, frame: Option<Rect>) -> SpaceId {
        let spaces = window_spaces(window).unwrap_or_default();
        self.space_among(&spaces, frame)
    }

    /// The Space a window on window server Spaces `spaces` is on, judged by
    /// the display holding `frame`.
    fn space_among(&self, spaces: &[u64], frame: Option<Rect>) -> SpaceId {
        let Some(display) = self.display_at(frame) else {
            return SpaceId(0);
        };
        let Ok(id) = u32::try_from(display.id.0) else {
            return display.space;
        };
        // The Space shown is the one the core was told of, not read again, so
        // the window lands on a Space the core knows.
        window_space(spaces, shown_space(display.space), id)
    }

    /// A display switched Space, or the user sent a window to another Space
    /// through Mission Control; neither tells the window itself.
    fn spaces_changed(&mut self) {
        let before: BTreeMap<DisplayId, SpaceId> =
            self.displays.iter().map(|d| (d.id, d.space)).collect();
        self.displays = displays(self.mtm);
        for display in self.displays.clone() {
            if before.get(&display.id) != Some(&display.space) {
                self.handle(Event::SpaceShown {
                    display: display.id,
                    space: display.space,
                });
            }
        }
        let moved: Vec<(usize, SpaceId)> = self
            .windows
            .iter()
            .enumerate()
            .filter_map(|(index, known)| {
                // A window whose Spaces cannot be read keeps the one it had:
                // it may lie on a Space no longer shown, so the shown one is
                // no better a guess.
                let spaces = window_spaces(&known.window)?;
                let space = self.space_among(&spaces, known.window.frame());
                (space != known.space).then_some((index, space))
            })
            .collect();
        for (index, space) in moved {
            self.windows[index].space = space;
            let window = self.windows[index].id;
            self.handle(Event::WindowSpaceChanged { window, space });
        }
        // Applications list only the windows of the Spaces being shown, so the
        // windows of a Space shown for the first time join now.
        let pids: Vec<i32> = self.observers.keys().copied().collect();
        for pid in pids {
            for window in application_windows(pid) {
                self.open(window);
            }
        }
    }

    /// The display holding the centre of `frame`, or the first display.
    fn display_at(&self, frame: Option<Rect>) -> Option<&DisplayInfo> {
        let on = |display: &&DisplayInfo| {
            frame.is_some_and(|frame| {
                let (x, y) = (frame.x + frame.w / 2, frame.y + frame.h / 2);
                let d = display.frame;
                d.x <= x && x < d.x + d.w && d.y <= y && y < d.y + d.h
            })
        };
        self.displays.iter().find(on).or(self.displays.first())
    }
}

/// Subscribes the session to applications launching, quitting and coming to
/// the front, and to switches of Space. The returned tokens keep the subscriptions alive.
fn workspace_observers(
    session: &Rc<RefCell<Session>>,
) -> Vec<Retained<ProtocolObject<dyn NSObjectProtocol>>> {
    let center = NSWorkspace::sharedWorkspace().notificationCenter();
    let subscribe = |name: &NSNotificationName, on: fn(&mut Session, i32)| {
        let this = Rc::downgrade(session);
        let block = RcBlock::new(move |notification: NonNull<NSNotification>| {
            let notification = unsafe { notification.as_ref() };
            let Some(app) = application_of(notification) else {
                return;
            };
            if app.activationPolicy() != NSApplicationActivationPolicy::Regular {
                return;
            }
            if let Some(session) = this.upgrade()
                && let Ok(mut session) = session.try_borrow_mut()
            {
                on(&mut session, app.processIdentifier());
            }
        });
        unsafe { center.addObserverForName_object_queue_usingBlock(Some(name), None, None, &block) }
    };
    let spaces = {
        let this = Rc::downgrade(session);
        let block = RcBlock::new(move |_: NonNull<NSNotification>| {
            if let Some(session) = this.upgrade()
                && let Ok(mut session) = session.try_borrow_mut()
            {
                session.spaces_changed();
            }
        });
        unsafe {
            center.addObserverForName_object_queue_usingBlock(
                Some(NSWorkspaceActiveSpaceDidChangeNotification),
                None,
                None,
                &block,
            )
        }
    };
    unsafe {
        vec![
            spaces,
            subscribe(
                NSWorkspaceDidLaunchApplicationNotification,
                Session::launched,
            ),
            subscribe(
                NSWorkspaceDidTerminateApplicationNotification,
                Session::terminated,
            ),
            subscribe(
                NSWorkspaceDidActivateApplicationNotification,
                Session::activated,
            ),
        ]
    }
}

fn application_of(notification: &NSNotification) -> Option<Retained<NSRunningApplication>> {
    notification
        .userInfo()?
        .objectForKey(unsafe { NSWorkspaceApplicationKey })?
        .downcast::<NSRunningApplication>()
        .ok()
}

impl Drop for Session {
    fn drop(&mut self) {
        if let Some(timer) = &self.indicator_timer {
            timer.invalidate();
        }
    }
}
