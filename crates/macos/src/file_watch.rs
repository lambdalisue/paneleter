use std::ffi::CString;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::ptr;

use crate::Readable;

/// Calls a handler on the main thread's run loop after a file may have
/// changed, for as long as this is kept.
///
/// Editors often save by writing a new file and renaming it over the old
/// one, which leaves a watch on the old file blind; so the directory is
/// watched too, and the file is opened again after every change. The handler
/// is also called for changes to other files of the directory, and is left
/// to find out whether the file itself changed.
pub struct FileWatch {
    _readable: Readable,
}

impl FileWatch {
    /// Watches `path`, or returns `None` when its directory cannot be watched.
    pub fn new(path: &Path, mut handler: impl FnMut() + 'static) -> Option<Self> {
        // SAFETY: `kqueue` returns a new descriptor or -1.
        let queue = unsafe { libc::kqueue() };
        if queue < 0 {
            return None;
        }
        // SAFETY: the descriptor is new and owned by nothing else.
        let queue = unsafe { OwnedFd::from_raw_fd(queue) };
        // Without the directory a file saved by renaming, or made after a
        // start without it, goes unseen, so there is no watch at all.
        let directory = watch(&queue, directory_of(path))?;
        let file = watch(&queue, path);
        let mut state = State {
            path: path.to_path_buf(),
            _directory: directory,
            file,
        };
        let fd = queue.as_raw_fd();
        let readable = Readable::new(fd, move || {
            drain(&queue);
            state.watch_again(&queue);
            handler();
        })?;
        Some(FileWatch {
            _readable: readable,
        })
    }
}

/// The descriptors being watched; closing one removes its watch.
struct State {
    path: PathBuf,
    _directory: OwnedFd,
    file: Option<OwnedFd>,
}

impl State {
    /// Watches the file now at the path, which may be another file than the
    /// one watched before, or none.
    ///
    /// Taking `self` whole also keeps the directory watch inside the handler
    /// that calls this; a closure using only some fields would let it drop.
    fn watch_again(&mut self, queue: &OwnedFd) {
        let file = watch(queue, &self.path);
        drop(std::mem::replace(&mut self.file, file));
    }
}

/// Opens `path` for watching only and adds it to `queue`.
fn watch(queue: &OwnedFd, path: &Path) -> Option<OwnedFd> {
    let name = CString::new(path.as_os_str().as_bytes()).ok()?;
    // SAFETY: `name` is a valid C string.
    let fd = unsafe { libc::open(name.as_ptr(), libc::O_EVTONLY) };
    if fd < 0 {
        return None;
    }
    // SAFETY: the descriptor is new and owned by nothing else.
    let fd = unsafe { OwnedFd::from_raw_fd(fd) };
    let change = libc::kevent {
        ident: fd.as_raw_fd() as usize,
        filter: libc::EVFILT_VNODE,
        flags: libc::EV_ADD | libc::EV_CLEAR,
        fflags: libc::NOTE_WRITE
            | libc::NOTE_EXTEND
            | libc::NOTE_DELETE
            | libc::NOTE_RENAME
            | libc::NOTE_ATTRIB,
        data: 0,
        udata: ptr::null_mut(),
    };
    // SAFETY: one change is passed and no events are asked for.
    let added = unsafe {
        libc::kevent(
            queue.as_raw_fd(),
            &change,
            1,
            ptr::null_mut(),
            0,
            ptr::null(),
        )
    };
    (added == 0).then_some(fd)
}

/// Takes every pending event off `queue`, so it is readable again only
/// after the next change.
fn drain(queue: &OwnedFd) {
    let now = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    let mut events: [libc::kevent; 8] = unsafe { std::mem::zeroed() };
    loop {
        // SAFETY: `events` has room for the count passed.
        let taken = unsafe {
            libc::kevent(
                queue.as_raw_fd(),
                ptr::null(),
                0,
                events.as_mut_ptr(),
                events.len() as i32,
                &now,
            )
        };
        if taken < events.len() as i32 {
            return;
        }
    }
}

/// The directory holding `path`, the current one for a bare file name.
fn directory_of(path: &Path) -> &Path {
    match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => Path::new("."),
    }
}

#[cfg(test)]
mod tests;
