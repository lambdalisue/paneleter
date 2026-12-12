use std::ffi::c_void;
use std::ptr::NonNull;

use objc2_application_services::{AXError, AXObserver, AXUIElement};
use objc2_core_foundation::{CFRetained, CFRunLoop, CFString, kCFRunLoopDefaultMode};

use crate::Window;

/// What happened to a window of an observed application.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    Created,
    Destroyed,
    Moved,
    Resized,
    Focused,
}

impl Change {
    const ALL: [Change; 5] = [
        Change::Created,
        Change::Destroyed,
        Change::Moved,
        Change::Resized,
        Change::Focused,
    ];

    fn notification(self) -> &'static str {
        match self {
            Change::Created => "AXWindowCreated",
            Change::Destroyed => "AXUIElementDestroyed",
            Change::Moved => "AXWindowMoved",
            Change::Resized => "AXWindowResized",
            Change::Focused => "AXFocusedWindowChanged",
        }
    }
}

type Handler = Box<dyn FnMut(Change, Window)>;

struct Context {
    pid: i32,
    handler: Handler,
}

/// Reports changes to the windows of one application on the current
/// thread's run loop, for as long as it is kept.
pub struct Observer {
    observer: CFRetained<AXObserver>,
    application: CFRetained<AXUIElement>,
    context: NonNull<Context>,
    rejected: Vec<(Change, i32)>,
}

impl Observer {
    /// Starts observing the application running as `pid`. Its windows'
    /// creation, moves, resizes and focus are reported; to hear of a window
    /// closing, pass it to [`Observer::watch`] as well.
    pub fn new(pid: i32, handler: impl FnMut(Change, Window) + 'static) -> Option<Self> {
        let mut raw: *mut AXObserver = std::ptr::null_mut();
        let error = unsafe { AXObserver::create(pid, Some(callback), NonNull::from(&mut raw)) };
        if error != AXError::Success {
            return None;
        }
        // SAFETY: a successful create hands over one reference.
        let observer = unsafe { CFRetained::from_raw(NonNull::new(raw)?) };
        let context = NonNull::from(Box::leak(Box::new(Context {
            pid,
            handler: Box::new(handler),
        })));
        let application = unsafe { AXUIElement::new_application(pid) };
        let mut this = Observer {
            observer,
            application,
            context,
            rejected: Vec::new(),
        };
        this.rejected = Change::ALL
            .into_iter()
            .filter(|change| *change != Change::Destroyed)
            .filter_map(|change| {
                let code = this.add(&this.application, change).err()?;
                Some((change, code))
            })
            .collect();
        let source = unsafe { this.observer.run_loop_source() };
        CFRunLoop::current()?.add_source(Some(&source), unsafe { kCFRunLoopDefaultMode });
        Some(this)
    }

    /// Reports when `window` closes. The system sends that notification only
    /// to observers of the window itself.
    /// Fails with the `AXError` code when the window cannot be observed.
    pub fn watch(&self, window: &Window) -> Result<(), i32> {
        self.add(window.element(), Change::Destroyed)
    }

    /// The changes the application refused to report, with the `AXError`
    /// code it answered with.
    pub fn rejected(&self) -> &[(Change, i32)] {
        &self.rejected
    }

    fn add(&self, element: &AXUIElement, change: Change) -> Result<(), i32> {
        let name = CFString::from_static_str(change.notification());
        let code = unsafe {
            self.observer
                .add_notification(element, &name, self.context.as_ptr().cast())
        };
        if code == AXError::Success {
            Ok(())
        } else {
            Err(code.0)
        }
    }
}

impl Drop for Observer {
    fn drop(&mut self) {
        let source = unsafe { self.observer.run_loop_source() };
        if let Some(run_loop) = CFRunLoop::current() {
            run_loop.remove_source(Some(&source), unsafe { kCFRunLoopDefaultMode });
        }
        // SAFETY: the context was leaked in `new`, and the callback can no
        // longer run once the source is off the run loop.
        drop(unsafe { Box::from_raw(self.context.as_ptr()) });
    }
}

unsafe extern "C-unwind" fn callback(
    _observer: NonNull<AXObserver>,
    element: NonNull<AXUIElement>,
    notification: NonNull<CFString>,
    context: *mut c_void,
) {
    // SAFETY: the context is the one `Observer::new` registered, alive until
    // the observer is dropped.
    let context = unsafe { &mut *context.cast::<Context>() };
    let name = unsafe { notification.as_ref() }.to_string();
    let Some(change) = Change::ALL
        .into_iter()
        .find(|change| change.notification() == name)
    else {
        return;
    };
    // SAFETY: the element is valid for the call; retaining keeps it past it.
    let element = unsafe { CFRetained::retain(element) };
    (context.handler)(change, Window::new(element, context.pid));
}
