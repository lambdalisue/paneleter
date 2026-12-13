use std::ffi::c_void;
use std::os::fd::RawFd;
use std::ptr::NonNull;

use objc2::MainThreadMarker;
use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy};
use objc2_core_foundation::{
    CFFileDescriptor, CFFileDescriptorContext, CFOptionFlags, CFRetained, CFRunLoop,
    CFRunLoopSource, kCFFileDescriptorReadCallBack, kCFRunLoopDefaultMode,
};

/// Runs the main thread's event loop, which delivers every notification,
/// callback and hotkey this crate sets up, until the process ends.
///
/// A bare run loop would deliver all but the hotkeys, which reach the process
/// as application events only an application's event loop dispatches.
pub fn run(mtm: MainThreadMarker) {
    let app = NSApplication::sharedApplication(mtm);
    app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    app.run();
}

/// Stops after the current callback has sent its final control reply.
pub fn stop(mtm: MainThreadMarker) {
    use objc2_app_kit::{NSEvent, NSEventModifierFlags, NSEventType};
    use objc2_foundation::NSPoint;
    let app = NSApplication::sharedApplication(mtm);
    app.stop(None);
    // The control callback is not an AppKit event. Wake nextEvent so run()
    // observes the stop request without waiting for user interaction.
    if let Some(event) = NSEvent::otherEventWithType_location_modifierFlags_timestamp_windowNumber_context_subtype_data1_data2(
        NSEventType::ApplicationDefined, NSPoint::ZERO, NSEventModifierFlags::empty(), 0., 0, None, 0, 0, 0,
    ) {
        app.postEvent_atStart(&event, true);
    }
    if let Some(run_loop) = CFRunLoop::current() {
        run_loop.wake_up();
    }
}

type Handler = Box<dyn FnMut()>;

/// Calls a handler on the current thread's run loop each time a file
/// descriptor becomes readable, for as long as it is kept.
pub struct Readable {
    descriptor: CFRetained<CFFileDescriptor>,
    source: CFRetained<CFRunLoopSource>,
    handler: NonNull<Handler>,
}

impl Readable {
    /// Watches `fd`, which stays owned by the caller and must outlive the
    /// watch.
    pub fn new(fd: RawFd, handler: impl FnMut() + 'static) -> Option<Self> {
        let handler = NonNull::from(Box::leak(Box::new(Box::new(handler) as Handler)));
        let context = CFFileDescriptorContext {
            version: 0,
            info: handler.as_ptr().cast(),
            retain: None,
            release: None,
            copyDescription: None,
        };
        let created = unsafe { CFFileDescriptor::new(None, fd, false, Some(callback), &context) }
            .and_then(|descriptor| {
                let source = CFFileDescriptor::new_run_loop_source(None, Some(&descriptor), 0)?;
                Some((descriptor, source))
            });
        let Some((descriptor, source)) = created else {
            // SAFETY: nothing else holds the handler yet.
            drop(unsafe { Box::from_raw(handler.as_ptr()) });
            return None;
        };
        descriptor.enable_call_backs(kCFFileDescriptorReadCallBack);
        CFRunLoop::current()?.add_source(Some(&source), unsafe { kCFRunLoopDefaultMode });
        Some(Readable {
            descriptor,
            source,
            handler,
        })
    }
}

impl Drop for Readable {
    fn drop(&mut self) {
        if let Some(run_loop) = CFRunLoop::current() {
            run_loop.remove_source(Some(&self.source), unsafe { kCFRunLoopDefaultMode });
        }
        self.descriptor.invalidate();
        // SAFETY: the handler was leaked in `new`, and the callback can no
        // longer run once the descriptor is invalidated.
        drop(unsafe { Box::from_raw(self.handler.as_ptr()) });
    }
}

unsafe extern "C-unwind" fn callback(
    descriptor: *mut CFFileDescriptor,
    _types: CFOptionFlags,
    handler: *mut c_void,
) {
    // SAFETY: the handler is the one `Readable::new` registered, alive until
    // the watch is dropped.
    let handler = unsafe { &mut *handler.cast::<Handler>() };
    handler();
    // A callback fires once per enabling, so it is enabled again for the
    // next time the descriptor becomes readable.
    if let Some(descriptor) = unsafe { descriptor.as_ref() } {
        descriptor.enable_call_backs(kCFFileDescriptorReadCallBack);
    }
}

/// A repeating main-thread callback, cancelled when its owner is dropped.
pub struct Timer {
    timer: objc2::rc::Retained<objc2_foundation::NSTimer>,
}
impl Timer {
    pub fn new(_mtm: MainThreadMarker, seconds: f64, callback: impl FnMut() + 'static) -> Self {
        use block2::RcBlock;
        use objc2_foundation::NSTimer;
        use std::cell::RefCell;
        let callback = RefCell::new(callback);
        let block = RcBlock::new(move |_: NonNull<NSTimer>| (callback.borrow_mut())());
        // SAFETY: callers construct and drop the timer on the main thread.
        let timer =
            unsafe { NSTimer::scheduledTimerWithTimeInterval_repeats_block(seconds, true, &block) };
        Self { timer }
    }
}
impl Drop for Timer {
    fn drop(&mut self) {
        self.timer.invalidate();
    }
}
