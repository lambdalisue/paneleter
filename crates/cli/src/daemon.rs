use std::io::ErrorKind;
use std::os::fd::AsRawFd;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};

use objc2::MainThreadMarker;
use paneleter_core::{HotkeyFile, LayoutFile};
use paneleter_macos::{Readable, Session, is_trusted};

use crate::{paths, protocol};

/// Runs the daemon on the main thread until the process is stopped.
pub fn run(layouts: Option<PathBuf>, hotkeys: Option<PathBuf>) -> Result<(), String> {
    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .init();
    let env = |key: &str| std::env::var_os(key);
    let path = layouts
        .or_else(|| paths::layout_file(env))
        .ok_or("no layout file: set HOME or pass --layouts")?;
    let file = load(&path)?;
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
    if let Some(path) = hotkeys.or_else(|| paths::hotkey_file(env)) {
        bind_hotkeys(&mut session.borrow_mut(), &path);
    }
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
    tracing::info!(layouts = %path.display(), socket = %socket.display(), "running");
    paneleter_macos::run(mtm);
    Ok(())
}

fn load(path: &Path) -> Result<LayoutFile, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    let file: LayoutFile = text
        .parse()
        .map_err(|error| format!("{}: {error}", path.display()))?;
    for warning in &file.warnings {
        tracing::warn!(file = %path.display(), %warning);
    }
    Ok(file)
}

/// Binds the hotkeys of the file at `path`. Without the file no key is
/// bound; a file that cannot be loaded is reported and binds nothing.
fn bind_hotkeys(session: &mut Session, path: &Path) {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == ErrorKind::NotFound => {
            tracing::info!(file = %path.display(), "no hotkey file; no keys are bound");
            return;
        }
        Err(error) => {
            tracing::warn!(file = %path.display(), %error, "cannot read the hotkey file");
            return;
        }
    };
    let file: HotkeyFile = match text.parse() {
        Ok(file) => file,
        Err(error) => {
            tracing::warn!(file = %path.display(), %error, "the hotkey file is invalid");
            return;
        }
    };
    for (hotkey, error) in session.use_hotkeys(file) {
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
