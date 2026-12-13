use std::cell::RefCell;
use std::ptr::NonNull;

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_app_kit::{NSEvent, NSEventMask, NSEventType};

/// Reports when the primary pointer button goes down and comes up in other
/// applications, which is where a user drags a window by its title bar.
pub struct PointerWatch {
    monitor: Retained<AnyObject>,
}

impl PointerWatch {
    /// Calls `handler` with `true` when the button goes down and `false`
    /// when it comes up.
    pub fn new(handler: impl FnMut(bool) + 'static) -> Option<Self> {
        let handler = RefCell::new(handler);
        let block = RcBlock::new(move |event: NonNull<NSEvent>| {
            // SAFETY: AppKit passes a live event for the call's duration.
            let pressed = match unsafe { event.as_ref() }.r#type() {
                NSEventType::LeftMouseDown => true,
                NSEventType::LeftMouseUp => false,
                _ => return,
            };
            if let Ok(mut handler) = handler.try_borrow_mut() {
                handler(pressed);
            }
        });
        let monitor = NSEvent::addGlobalMonitorForEventsMatchingMask_handler(
            NSEventMask::LeftMouseDown | NSEventMask::LeftMouseUp,
            &block,
        )?;
        Some(PointerWatch { monitor })
    }
}

impl Drop for PointerWatch {
    fn drop(&mut self) {
        // SAFETY: the monitor is the object `addGlobalMonitor…` returned.
        unsafe { NSEvent::removeMonitor(&self.monitor) };
    }
}
