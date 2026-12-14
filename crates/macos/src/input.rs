use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::ptr::NonNull;

use objc2_core_foundation::{
    CFMachPort, CFRetained, CFRunLoop, CFRunLoopSource, kCFRunLoopCommonModes,
};
use objc2_core_graphics::{
    CGEvent, CGEventFlags, CGEventMask, CGEventTapLocation, CGEventTapOptions, CGEventTapPlacement,
    CGEventTapProxy, CGEventType,
};
use paneleter_core::{ActivationKey, Modifier, Point};

/// What the user did with the pointer and keyboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Input {
    /// The primary button went down at the point.
    Pressed(Point),
    /// The primary button came up at the point.
    Released(Point),
    /// The pointer moved to the point with the primary button down.
    Dragged(Point),
    /// The pointer moved to the point with no button down.
    Moved(Point),
    /// The modifiers held changed, with the pointer at the point; `true`
    /// while every modifier of the activation key is held.
    Activation(bool, Point),
}

struct Context {
    flag: CGEventFlags,
    observer: Cell<*const CFMachPort>,
    interceptor: Cell<*const CFMachPort>,
    /// The interceptor is on, so pointer buttons are reported from there.
    intercepting: Cell<bool>,
    held: Cell<bool>,
    button_down: Cell<bool>,
    /// Answers whether the input is paneleter's alone, so the application
    /// under the pointer must not receive it.
    handler: RefCell<Box<dyn FnMut(Input) -> bool>>,
}

impl Context {
    /// Turns the interceptor on only while the activation key is held or a
    /// button press it saw is still down. A tap that can withhold events
    /// holds up every application's input while this thread is busy, as in
    /// a synchronous Accessibility call to one of those applications, which
    /// then times out.
    fn update_interceptor(&self) {
        let on = self.held.get() || (self.intercepting.get() && self.button_down.get());
        if on != self.intercepting.get() {
            self.intercepting.set(on);
            // SAFETY: the tap outlives its context's use.
            if let Some(tap) = unsafe { self.interceptor.get().as_ref() } {
                CGEvent::tap_enable(tap, on);
            }
        }
    }

    fn report(&self, input: Input) -> bool {
        self.handler
            .try_borrow_mut()
            .is_ok_and(|mut handler| handler(input))
    }
}

struct Tap {
    port: CFRetained<CFMachPort>,
    source: CFRetained<CFRunLoopSource>,
}

/// Watches the pointer and keyboard through event taps. An observing tap
/// always reports; an intercepting one, which can keep a grabbed window's
/// pointer events from reaching the application, runs only while the
/// activation key is in use.
pub struct InputWatch {
    observer: Tap,
    interceptor: Tap,
    context: NonNull<Context>,
}

fn mask(kinds: &[CGEventType]) -> CGEventMask {
    kinds.iter().fold(0, |mask, kind| mask | 1 << kind.0)
}

fn tap(
    options: CGEventTapOptions,
    mask: CGEventMask,
    callback: unsafe extern "C-unwind" fn(
        CGEventTapProxy,
        CGEventType,
        NonNull<CGEvent>,
        *mut c_void,
    ) -> *mut CGEvent,
    context: NonNull<Context>,
) -> Option<Tap> {
    // SAFETY: the callbacks match the tap callback signature, and the
    // context outlives the tap, which `drop` invalidates first.
    let port = unsafe {
        CGEvent::tap_create(
            CGEventTapLocation::SessionEventTap,
            CGEventTapPlacement::HeadInsertEventTap,
            options,
            mask,
            Some(callback),
            context.as_ptr().cast(),
        )
    }?;
    let source = CFMachPort::new_run_loop_source(None, Some(&port), 0)?;
    CFRunLoop::current()?.add_source(Some(&source), unsafe { kCFRunLoopCommonModes });
    Some(Tap { port, source })
}

impl Tap {
    fn remove(&self) {
        CGEvent::tap_enable(&self.port, false);
        if let Some(run_loop) = CFRunLoop::current() {
            run_loop.remove_source(Some(&self.source), unsafe { kCFRunLoopCommonModes });
        }
        self.port.invalidate();
    }
}

impl InputWatch {
    pub fn new(
        activation: &ActivationKey,
        handler: impl FnMut(Input) -> bool + 'static,
    ) -> Option<Self> {
        let flag =
            activation
                .modifiers()
                .into_iter()
                .fold(CGEventFlags::empty(), |flags, modifier| {
                    flags
                        | match modifier {
                            Modifier::Ctrl => CGEventFlags::MaskControl,
                            Modifier::Alt => CGEventFlags::MaskAlternate,
                            Modifier::Shift => CGEventFlags::MaskShift,
                            Modifier::Super => CGEventFlags::MaskCommand,
                        }
                });
        let context = NonNull::from(Box::leak(Box::new(Context {
            flag,
            observer: Cell::new(std::ptr::null()),
            interceptor: Cell::new(std::ptr::null()),
            intercepting: Cell::new(false),
            held: Cell::new(false),
            button_down: Cell::new(false),
            handler: RefCell::new(Box::new(handler)),
        })));
        let buttons = [
            CGEventType::LeftMouseDown,
            CGEventType::LeftMouseUp,
            CGEventType::LeftMouseDragged,
        ];
        let observer = tap(
            CGEventTapOptions::ListenOnly,
            mask(&buttons) | mask(&[CGEventType::MouseMoved, CGEventType::FlagsChanged]),
            observe,
            context,
        );
        let interceptor = tap(
            CGEventTapOptions::Default,
            mask(&buttons),
            intercept,
            context,
        );
        let (observer, interceptor) = match (observer, interceptor) {
            (Some(observer), Some(interceptor)) => (observer, interceptor),
            (observer, interceptor) => {
                for tap in observer.iter().chain(&interceptor) {
                    tap.remove();
                }
                // SAFETY: the taps that were made no longer call back, so
                // nothing else holds the context.
                drop(unsafe { Box::from_raw(context.as_ptr()) });
                return None;
            }
        };
        CGEvent::tap_enable(&interceptor.port, false);
        // SAFETY: the context is live until `drop`.
        let shared = unsafe { context.as_ref() };
        shared.observer.set(&*observer.port);
        shared.interceptor.set(&*interceptor.port);
        Some(InputWatch {
            observer,
            interceptor,
            context,
        })
    }
}

impl Drop for InputWatch {
    fn drop(&mut self) {
        self.interceptor.remove();
        self.observer.remove();
        // SAFETY: the taps no longer call back, so nothing else holds the context.
        drop(unsafe { Box::from_raw(self.context.as_ptr()) });
    }
}

fn point(event: &CGEvent) -> Point {
    let location = CGEvent::location(Some(event));
    Point {
        x: location.x.floor() as i32,
        y: location.y.floor() as i32,
    }
}

fn button(kind: CGEventType, event: &CGEvent) -> Option<Input> {
    match kind {
        CGEventType::LeftMouseDown => Some(Input::Pressed(point(event))),
        CGEventType::LeftMouseUp => Some(Input::Released(point(event))),
        CGEventType::LeftMouseDragged => Some(Input::Dragged(point(event))),
        _ => None,
    }
}

fn reenable(kind: CGEventType, tap: *const CFMachPort, on: bool) -> bool {
    let disabled = matches!(
        kind,
        CGEventType::TapDisabledByTimeout | CGEventType::TapDisabledByUserInput
    );
    // SAFETY: the tap outlives its own callbacks.
    if disabled
        && on
        && let Some(tap) = unsafe { tap.as_ref() }
    {
        CGEvent::tap_enable(tap, true);
    }
    disabled
}

unsafe extern "C-unwind" fn observe(
    _proxy: CGEventTapProxy,
    kind: CGEventType,
    event: NonNull<CGEvent>,
    context: *mut c_void,
) -> *mut CGEvent {
    // SAFETY: the tap was created with a live `Context`.
    let context = unsafe { &*context.cast::<Context>() };
    let pass = event.as_ptr();
    if reenable(kind, context.observer.get(), true) {
        return pass;
    }
    // SAFETY: the event is live for the call's duration.
    let event = unsafe { event.as_ref() };
    let input = match kind {
        CGEventType::MouseMoved => Input::Moved(point(event)),
        CGEventType::FlagsChanged => {
            let held = CGEvent::flags(Some(event)).contains(context.flag);
            context.held.set(held);
            context.update_interceptor();
            Input::Activation(held, point(event))
        }
        _ if context.intercepting.get() => return pass,
        _ => match button(kind, event) {
            Some(input) => input,
            None => return pass,
        },
    };
    context.report(input);
    pass
}

unsafe extern "C-unwind" fn intercept(
    _proxy: CGEventTapProxy,
    kind: CGEventType,
    event: NonNull<CGEvent>,
    context: *mut c_void,
) -> *mut CGEvent {
    // SAFETY: the tap was created with a live `Context`.
    let context = unsafe { &*context.cast::<Context>() };
    let pass = event.as_ptr();
    if reenable(kind, context.interceptor.get(), context.intercepting.get()) {
        return pass;
    }
    // SAFETY: the event is live for the call's duration.
    let Some(input) = button(kind, unsafe { event.as_ref() }) else {
        return pass;
    };
    match input {
        Input::Pressed(_) => context.button_down.set(true),
        Input::Released(_) => context.button_down.set(false),
        _ => {}
    }
    let consumed = context.report(input);
    context.update_interceptor();
    if consumed { std::ptr::null_mut() } else { pass }
}
