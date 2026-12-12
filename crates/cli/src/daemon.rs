use std::cell::RefCell;
use std::io::ErrorKind;
use std::os::fd::AsRawFd;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use objc2::MainThreadMarker;
use paneleter_core::{Hotkey, HotkeyFile, LayoutFile};
use paneleter_macos::{FileWatch, HotkeyError, KeyboardLayoutWatch, Readable, Session, is_trusted};

use crate::reload::{Outcome, Reload};
use crate::{paths, protocol};

/// Runs the daemon on the main thread until the process is stopped.
pub fn run(layouts: Option<PathBuf>, hotkeys: Option<PathBuf>) -> Result<(), String> {
    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();
    let env = |key: &str| std::env::var_os(key);
    let layouts = layouts
        .or_else(|| paths::layout_file(env))
        .ok_or("no layout file: set HOME or pass --layouts")?;
    let mut layout_reload = Reload::default();
    let file = match layout_reload.take::<LayoutFile>(std::fs::read_to_string(&layouts)) {
        Outcome::Changed(file) => file,
        Outcome::Failed(problem) => return Err(format!("{}: {problem}", layouts.display())),
        Outcome::Same => unreachable!("a first read either changes or fails"),
    };
    warn_about(&layouts, &file);
    let mtm = MainThreadMarker::new().ok_or("the daemon must run on the main thread")?;
    if !is_trusted(true) {
        return Err(
            "grant the Accessibility permission to the app running paneleter, then start it again"
                .into(),
        );
    }
    let socket = paths::socket(env);
    let listener = listen(&socket)?;
    listener
        .set_nonblocking(true)
        .map_err(|error| format!("cannot listen on {}: {error}", socket.display()))?;
    let session = Session::start(file, mtm);
    let _layout_watch = watched(&layouts, {
        let session = Rc::clone(&session);
        let path = layouts.clone();
        move || reload_layouts(&session, &path, &mut layout_reload)
    });
    let hotkey_watches = hotkeys.or_else(|| paths::hotkey_file(env)).map(|path| {
        let mut reload = Reload::default();
        let file = watched(&path, {
            let session = Rc::clone(&session);
            let path = path.clone();
            move || reload_hotkeys(&session, &path, &mut reload)
        });
        let keyboard = KeyboardLayoutWatch::new(mtm, {
            let session = Rc::clone(&session);
            move || {
                if let Ok(mut session) = session.try_borrow_mut() {
                    warn_unbound(&path, session.rebind_hotkeys());
                }
            }
        });
        (file, keyboard)
    });
    let _commands = Readable::new(listener.as_raw_fd(), move || {
        while let Ok((stream, _)) = listener.accept() {
            if let Err(error) = stream.set_nonblocking(false) {
                tracing::warn!(%error, "dropped a client");
                continue;
            }
            protocol::serve(stream, |request| session.borrow_mut().request(request));
        }
    })
    .ok_or("cannot watch the socket")?;
    tracing::info!(layouts = %layouts.display(), socket = %socket.display(), "running");
    paneleter_macos::run(mtm);
    drop(hotkey_watches);
    Ok(())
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
fn reload_hotkeys(session: &RefCell<Session>, path: &Path, reload: &mut Reload) {
    let read = match std::fs::read_to_string(path) {
        // Only a file missing from the start means no hotkeys; once some are
        // bound, a missing file is one that cannot be read, as while an
        // editor saves by removing it first.
        Err(error) if error.kind() == ErrorKind::NotFound && !reload.has_applied() => {
            Ok(String::new())
        }
        read => read,
    };
    match reload.take::<HotkeyFile>(read) {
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
