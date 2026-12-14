use std::cell::RefCell;
use std::fs::File;
use std::io::ErrorKind;
use std::os::fd::AsRawFd;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;
use std::rc::Rc;
use std::sync::Mutex;

use objc2::MainThreadMarker;
use paneleter_core::{Hotkey, HotkeyFile, LayoutFile, RulesFile};
use paneleter_macos::{
    FileWatch, HotkeyError, KeyboardLayoutWatch, Readable, Session, StatusItem, is_trusted,
};

use paneleter_settings::Paths;

use crate::host::DaemonHost;
use crate::reload::{Outcome, Reload};
use crate::settings::Loaded;
use crate::{args::DaemonArgs, control::Operation, recovery::Recovery, snapshots::SnapshotStore};
use crate::{paths, protocol};

/// Runs the daemon on the main thread until the process is stopped, logging
/// to `log`, or to standard error without one.
pub fn run(arguments: DaemonArgs, log: Option<File>) -> Result<(), String> {
    let loaded = crate::settings::load(&arguments, |key| std::env::var_os(key))?;
    crate::settings::validate(&loaded)?;
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info"));
    match log {
        Some(file) => tracing_subscriber::fmt()
            .with_writer(Mutex::new(file))
            .with_ansi(false)
            .with_env_filter(filter)
            .init(),
        None => tracing_subscriber::fmt()
            .with_writer(std::io::stderr)
            .with_env_filter(filter)
            .init(),
    }
    let paths = Paths {
        config: loaded.config_path.clone().unwrap_or_default(),
        layouts: loaded.daemon.layouts.clone().unwrap_or_default(),
        hotkeys: loaded.daemon.hotkeys.clone().unwrap_or_default(),
        rules: loaded.daemon.rules.clone().unwrap_or_default(),
        snapshots: loaded.daemon.snapshot_dir.clone().unwrap_or_default(),
    };
    Err(paneleter_settings::run(move || {
        let mtm = MainThreadMarker::new().ok_or("the daemon must run on the main thread")?;
        let socket = paths::socket(|key| std::env::var_os(key));
        let listener = listen(&socket)?;
        listener
            .set_nonblocking(true)
            .map_err(|error| format!("cannot listen on {}: {error}", socket.display()))?;
        let started: Rc<RefCell<Option<Started>>> = Rc::default();
        let status_item = Rc::new(StatusItem::new(
            mtm,
            paneleter_settings::show,
            {
                let started = Rc::clone(&started);
                move || {
                    let started = started.borrow();
                    let Some(started) = started.as_ref() else {
                        return false;
                    };
                    let mut session = started.session.borrow_mut();
                    if session.is_paused() {
                        session.resume();
                    } else {
                        session.pause();
                    }
                    session.is_paused()
                }
            },
            {
                let started = Rc::clone(&started);
                move || {
                    if let Err(problem) = carry_out(&started, Operation::Quit) {
                        tracing::warn!(%problem, "could not quit");
                    }
                }
            },
        ));
        let commands = Readable::new(listener.as_raw_fd(), {
            let started = Rc::clone(&started);
            move || {
                while let Ok((stream, _)) = listener.accept() {
                    if let Err(error) = stream.set_nonblocking(false) {
                        tracing::warn!(%error, "dropped a client");
                        continue;
                    }
                    protocol::serve(stream, |operation| carry_out(&started, operation));
                }
            }
        })
        .ok_or("cannot watch the socket")?;
        let permission_wait = if is_trusted(!arguments.background) {
            *started.borrow_mut() = Some(Started::new(mtm, arguments, loaded)?);
            None
        } else {
            tracing::warn!("waiting for the Accessibility permission");
            status_item.show_note(Some("Waiting for Accessibility permission…"));
            let mut pending = Some((arguments, loaded));
            let started = Rc::clone(&started);
            let status_item = Rc::clone(&status_item);
            Some(paneleter_macos::Timer::new(mtm, 2., move || {
                if pending.is_none() || !is_trusted(false) {
                    return;
                }
                let (arguments, loaded) = pending.take().expect("checked above");
                status_item.show_note(None);
                match Started::new(mtm, arguments, loaded) {
                    Ok(running) => *started.borrow_mut() = Some(running),
                    Err(problem) => {
                        tracing::error!(%problem, "could not start");
                        paneleter_macos::stop(mtm);
                    }
                }
            }))
        };
        tracing::info!(socket = %socket.display(), "running");
        Ok(Rc::new(DaemonHost {
            started,
            paths,
            _kept: Box::new((status_item, commands, permission_wait)),
        }) as Rc<dyn paneleter_settings::Host>)
    }))
}

/// Carries out a control request; before window management has started,
/// only those that need no windows.
pub(crate) fn carry_out(
    started: &RefCell<Option<Started>>,
    operation: Operation,
) -> Result<(), String> {
    let recovery = started
        .borrow()
        .as_ref()
        .map(|started| Rc::clone(&started.recovery));
    match (recovery, operation) {
        (Some(recovery), operation) => recovery.borrow_mut().carry_out(operation),
        (None, Operation::Ping) => Ok(()),
        (None, Operation::OpenSettings) => {
            paneleter_settings::show();
            Ok(())
        }
        (None, Operation::Quit) => {
            let mtm = MainThreadMarker::new().ok_or("shutdown must run on the main thread")?;
            paneleter_macos::stop(mtm);
            Ok(())
        }
        (None, _) => Err("waiting for the Accessibility permission".into()),
    }
}

/// Window management once it has started, kept for as long as it runs.
pub(crate) struct Started {
    pub(crate) session: Rc<RefCell<Session>>,
    recovery: Rc<RefCell<Recovery>>,
    _watches: Vec<Option<FileWatch>>,
    _keyboard: Option<KeyboardLayoutWatch>,
}

impl Started {
    fn new(mtm: MainThreadMarker, arguments: DaemonArgs, loaded: Loaded) -> Result<Self, String> {
        let layouts_explicit = loaded.layouts_explicit;
        let rules_explicit = loaded.rules_explicit;
        let config_path = loaded.config_path;
        let options = loaded.daemon;
        let running = Rc::new(RefCell::new(options.clone()));
        let layouts = options
            .layouts
            .clone()
            .ok_or("no layout file: set HOME or pass --layouts")?;
        let mut layout_reload = Reload::default();
        let file = match layout_reload.take::<LayoutFile>(match std::fs::read_to_string(&layouts) {
            Err(error) if error.kind() == ErrorKind::NotFound && !layouts_explicit => {
                Ok(String::new())
            }
            read => read,
        }) {
            Outcome::Changed(file) => file,
            Outcome::Failed(problem) => return Err(format!("{}: {problem}", layouts.display())),
            Outcome::Same => unreachable!("a first read either changes or fails"),
        };
        warn_about(&layouts, &file);
        let snapshot_dir = options
            .snapshot_dir
            .clone()
            .ok_or("no snapshot directory: set HOME or pass --snapshot-dir")?;
        let store = SnapshotStore::new(snapshot_dir);
        // Read before adopting windows or starting autosave. A corrupt source must
        // never be replaced by a fresh empty session on a failed startup.
        let startup = if options.restore == "none" {
            None
        } else {
            let snapshot = store.load(&options.restore)?;
            if snapshot.is_none() && options.restore != "latest" {
                return Err(format!("snapshot `{}` does not exist", options.restore));
            }
            snapshot
        };
        let session = Session::start(
            file,
            mtm,
            options.indicators,
            options.borders.clone(),
            options.overlay.clone(),
            &options.activation_key,
        );
        let mut rule_reload = Reload::default();
        if let Some(path) = &options.rules {
            let read = match std::fs::read_to_string(path) {
                Err(error) if error.kind() == ErrorKind::NotFound && !rules_explicit => {
                    Ok(String::new())
                }
                read => read,
            };
            match rule_reload.take::<RulesFile>(read) {
                Outcome::Changed(rules) => session.borrow_mut().use_display_rules(&rules)?,
                Outcome::Failed(problem) => return Err(format!("{}: {problem}", path.display())),
                Outcome::Same => unreachable!("initial read"),
            }
        }
        let rule_watch = options.rules.as_ref().and_then(|path| {
            watched(path, {
                let session = Rc::clone(&session);
                let path = path.clone();
                move || match rule_reload.take::<RulesFile>(std::fs::read_to_string(&path)) {
                    Outcome::Changed(rules) => {
                        if let Err(problem) = session.borrow_mut().use_display_rules(&rules) {
                            tracing::warn!(%problem, "kept display policies");
                        }
                    }
                    Outcome::Failed(problem) => tracing::warn!(%problem, "kept display policies"),
                    Outcome::Same => {}
                }
            })
        });
        let recovery = Rc::new(RefCell::new(Recovery::new(
            Rc::clone(&session),
            store,
            options.rules.clone(),
        )));
        if let Some(snapshot) = startup {
            recovery.borrow_mut().restore(&options.restore, &snapshot);
        }
        if options.apply_rules {
            recovery.borrow_mut().carry_out(Operation::ApplyRules)?;
        }
        if options.autosave_seconds != 0 {
            recovery.borrow_mut().autosave()?;
        }
        let autosave = Rc::new(RefCell::new(autosaving(
            mtm,
            &recovery,
            options.autosave_seconds,
        )));
        let layout_watch = watched(&layouts, {
            let session = Rc::clone(&session);
            let path = layouts.clone();
            move || reload_layouts(&session, &path, &mut layout_reload)
        });
        let (hotkey_watch, keyboard) = match options.hotkeys.clone() {
            None => (None, None),
            Some(path) => {
                let mut reload = Reload::default();
                let file = watched(&path, {
                    let session = Rc::clone(&session);
                    let running = Rc::clone(&running);
                    let path = path.clone();
                    move || {
                        let activation = running.borrow().activation_key.clone();
                        reload_hotkeys(&session, &path, &mut reload, &activation);
                    }
                });
                let keyboard = KeyboardLayoutWatch::new(mtm, {
                    let session = Rc::clone(&session);
                    move || {
                        if let Ok(mut session) = session.try_borrow_mut() {
                            warn_unbound(&path, session.rebind_hotkeys());
                        }
                    }
                });
                (file, Some(keyboard))
            }
        };
        let config_watch = config_path.and_then(|path| {
            watched(&path, {
                let session = Rc::clone(&session);
                let recovery = Rc::clone(&recovery);
                let path = path.clone();
                move || apply_settings(&arguments, &path, &session, &recovery, &running, &autosave)
            })
        });
        tracing::info!(layouts = %layouts.display(), "managing windows");
        Ok(Self {
            session,
            recovery,
            _watches: vec![rule_watch, layout_watch, hotkey_watch, config_watch],
            _keyboard: keyboard,
        })
    }
}

/// Applies `config.toml` as saved at `path` to the running daemon; settings
/// that cannot be applied are reported and those in effect stay.
fn apply_settings(
    arguments: &DaemonArgs,
    path: &Path,
    session: &RefCell<Session>,
    recovery: &Rc<RefCell<Recovery>>,
    running: &RefCell<paneleter_core::DaemonConfig>,
    autosave: &RefCell<Option<paneleter_macos::Timer>>,
) {
    let next = match crate::settings::load(arguments, |key| std::env::var_os(key)) {
        Ok(loaded) => loaded.daemon,
        Err(problem) => {
            tracing::warn!(%problem, "kept the settings in effect");
            return;
        }
    };
    let hotkeys = next
        .hotkeys
        .as_ref()
        .and_then(|path| std::fs::read_to_string(path).ok());
    let update = match crate::settings::update(&running.borrow(), &next, hotkeys.as_deref()) {
        Ok(Some(update)) => update,
        Ok(None) => return,
        Err(problem) => {
            tracing::warn!(%problem, "kept the settings in effect");
            return;
        }
    };
    let Ok(mut session) = session.try_borrow_mut() else {
        return;
    };
    let config = update.config;
    session.use_settings(
        config.indicators,
        config.borders.clone(),
        config.overlay.clone(),
        &config.activation_key,
    );
    if let (Some(file), Some(hotkeys)) = (update.hotkeys, &config.hotkeys) {
        warn_unbound(hotkeys, session.use_hotkeys(file));
    }
    drop(session);
    if config.autosave_seconds != running.borrow().autosave_seconds {
        let mtm = MainThreadMarker::new().expect("file watches run on the main thread");
        *autosave.borrow_mut() = autosaving(mtm, recovery, config.autosave_seconds);
    }
    *running.borrow_mut() = config;
    tracing::info!(file = %path.display(), "applied the settings");
}

/// Saves the latest snapshot every `seconds`, or never when it is zero.
fn autosaving(
    mtm: MainThreadMarker,
    recovery: &Rc<RefCell<Recovery>>,
    seconds: u64,
) -> Option<paneleter_macos::Timer> {
    (seconds != 0).then(|| {
        let recovery = Rc::clone(recovery);
        paneleter_macos::Timer::new(mtm, seconds as f64, move || {
            if let Err(problem) = recovery.borrow_mut().autosave() {
                tracing::warn!(%problem, "could not save latest snapshot");
            }
        })
    })
}

/// Watches the file at `path` and calls `reload` after every change, and
/// once as soon as the watch is in place, for a save made before it was.
fn watched(path: &Path, reload: impl FnMut() + 'static) -> Option<FileWatch> {
    let reload = Rc::new(RefCell::new(reload));
    let watch = FileWatch::new(path, {
        let reload = Rc::clone(&reload);
        move || (reload.borrow_mut())()
    });
    if watch.is_none() {
        tracing::warn!(file = %path.display(), "cannot watch the file; a change to it needs a restart");
    }
    (reload.borrow_mut())();
    watch
}

/// Applies the layout file at `path` if it changed; a file that cannot be
/// read or is invalid is reported and the layouts in effect stay.
fn reload_layouts(session: &RefCell<Session>, path: &Path, reload: &mut Reload) {
    match reload.take::<LayoutFile>(std::fs::read_to_string(path)) {
        Outcome::Same => {}
        Outcome::Changed(file) => {
            warn_about(path, &file);
            let Ok(mut session) = session.try_borrow_mut() else {
                return;
            };
            session.use_layouts(file);
            tracing::info!(file = %path.display(), "reloaded the layout file");
        }
        Outcome::Failed(problem) => {
            tracing::warn!(file = %path.display(), %problem, "kept the layouts in effect");
        }
    }
}

/// Binds the hotkeys of the file at `path` if it changed. Without the file
/// from the start no key is bound; a file that cannot be read or is invalid
/// is reported and the hotkeys in effect stay.
fn reload_hotkeys(
    session: &RefCell<Session>,
    path: &Path,
    reload: &mut Reload,
    activation: &paneleter_core::ActivationKey,
) {
    let read = match std::fs::read_to_string(path) {
        // Only a file missing from the start means no hotkeys; once some are
        // bound, a missing file is one that cannot be read, as while an
        // editor saves by removing it first.
        Err(error) if error.kind() == ErrorKind::NotFound && !reload.has_applied() => {
            Ok(String::new())
        }
        read => read,
    };
    match reload.take_with(read, |text| HotkeyFile::with_activation(text, activation)) {
        Outcome::Same => {}
        Outcome::Changed(file) => {
            let Ok(mut session) = session.try_borrow_mut() else {
                return;
            };
            let count = file.bindings.len();
            warn_unbound(path, session.use_hotkeys(file));
            tracing::info!(file = %path.display(), count, "bound the hotkeys");
        }
        Outcome::Failed(problem) => {
            tracing::warn!(file = %path.display(), %problem, "kept the hotkeys in effect");
        }
    }
}

fn warn_about(path: &Path, file: &LayoutFile) {
    for warning in &file.warnings {
        tracing::warn!(file = %path.display(), %warning);
    }
}

fn warn_unbound(path: &Path, unbound: Vec<(Hotkey, HotkeyError)>) {
    for (hotkey, error) in unbound {
        tracing::warn!(file = %path.display(), %hotkey, %error, "a hotkey is left unbound");
    }
}

/// Binds the socket, taking over one left behind by a daemon that is no
/// longer running, but never one a running daemon still listens on.
fn listen(socket: &Path) -> Result<UnixListener, String> {
    match UnixListener::bind(socket) {
        Err(error) if error.kind() == ErrorKind::AddrInUse => {
            if UnixStream::connect(socket).is_ok() {
                return Err(format!(
                    "a daemon is already running at {}",
                    socket.display()
                ));
            }
            std::fs::remove_file(socket)
                .and_then(|()| UnixListener::bind(socket))
                .map_err(|error| format!("cannot listen on {}: {error}", socket.display()))
        }
        result => result.map_err(|error| format!("cannot listen on {}: {error}", socket.display())),
    }
}
