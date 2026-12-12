use std::ffi::c_void;
use std::ptr::NonNull;

use crate::display_space;
use crate::screen_frame::{AppKitFrame, exclude_menu_bar, work_area};
use crate::spaces::shown_spaces;
use objc2::MainThreadMarker;
use objc2_app_kit::NSScreen;
use objc2_core_graphics::{
    CGDirectDisplayID, CGDisplayBounds, CGDisplayChangeSummaryFlags,
    CGDisplayRegisterReconfigurationCallback, CGDisplayRemoveReconfigurationCallback, CGError,
    CGGetActiveDisplayList, kCGMainMenuWindowLevel,
};
use objc2_foundation::{NSNumber, ns_string};
use paneleter_core::{DisplayId, DisplayInfo, Rect};

/// The displays in use, with their frames in the global coordinates windows
/// use. AppKit must be asked for the names, so this runs on the main thread.
///
/// Each display carries the Space it shows. Where that cannot be read, the
/// display counts as showing one Space, numbered after the display.
pub fn displays(mtm: MainThreadMarker) -> Vec<DisplayInfo> {
    let mut ids = [0 as CGDirectDisplayID; 32];
    let mut count = 0;
    let error = unsafe { CGGetActiveDisplayList(ids.len() as u32, ids.as_mut_ptr(), &mut count) };
    if error != CGError::Success {
        return Vec::new();
    }
    let screens: Vec<_> = NSScreen::screens(mtm)
        .iter()
        .filter_map(|screen| {
            let number = screen
                .deviceDescription()
                .objectForKey(ns_string!("NSScreenNumber"))?
                .downcast::<NSNumber>()
                .ok()?;
            Some((
                number.unsignedIntValue(),
                screen.localizedName().to_string(),
                screen.frame(),
                screen.visibleFrame(),
            ))
        })
        .collect();
    let ids = &ids[..count as usize];
    let shown = shown_spaces(ids);
    let menu_bars = menu_bars();
    ids.iter()
        .map(|&id| {
            let bounds = CGDisplayBounds(id);
            let display = Rect {
                x: bounds.origin.x.round() as i32,
                y: bounds.origin.y.round() as i32,
                w: bounds.size.width.round() as i32,
                h: bounds.size.height.round() as i32,
            };
            let screen = screens.iter().find(|(number, _, _, _)| *number == id);
            let frame = screen
                .map(|(_, _, full, visible)| {
                    work_area(
                        display,
                        AppKitFrame {
                            x: full.origin.x,
                            y: full.origin.y,
                            w: full.size.width,
                            h: full.size.height,
                        },
                        AppKitFrame {
                            x: visible.origin.x,
                            y: visible.origin.y,
                            w: visible.size.width,
                            h: visible.size.height,
                        },
                    )
                })
                .unwrap_or(display);
            let frame = menu_bars
                .iter()
                .fold(frame, |frame, &bar| exclude_menu_bar(frame, display, bar));
            DisplayInfo {
                id: DisplayId(u64::from(id)),
                name: screen
                    .map(|(_, name, _, _)| name.clone())
                    .unwrap_or_default(),
                frame,
                space: display_space(shown.get(&id).copied(), id),
            }
        })
        .collect()
}

/// visibleFrame omits secondary menu bars when displays share Spaces.
/// Window Server reports their actual on-screen bounds even in that mode.
fn menu_bars() -> Vec<Rect> {
    crate::window_info::on_screen_windows()
        .into_iter()
        .filter(|window| {
            window.owner == "Window Server" && window.layer == i64::from(kCGMainMenuWindowLevel)
        })
        .map(|window| window.frame)
        .collect()
}

type Handler = Box<dyn FnMut()>;

/// Calls a handler on the main thread's run loop after the displays change:
/// one is connected or disconnected, moved, or set to another resolution.
pub struct DisplayWatch {
    handler: NonNull<Handler>,
}

impl DisplayWatch {
    pub fn new(handler: impl FnMut() + 'static) -> Option<Self> {
        let handler = NonNull::from(Box::leak(Box::new(Box::new(handler) as Handler)));
        let error = unsafe {
            CGDisplayRegisterReconfigurationCallback(Some(reconfigured), handler.as_ptr().cast())
        };
        if error != CGError::Success {
            // SAFETY: the system did not take the handler.
            drop(unsafe { Box::from_raw(handler.as_ptr()) });
            return None;
        }
        Some(DisplayWatch { handler })
    }
}

impl Drop for DisplayWatch {
    fn drop(&mut self) {
        unsafe {
            CGDisplayRemoveReconfigurationCallback(Some(reconfigured), self.handler.as_ptr().cast())
        };
        // SAFETY: the handler was leaked in `new`, and the callback is gone.
        drop(unsafe { Box::from_raw(self.handler.as_ptr()) });
    }
}

unsafe extern "C-unwind" fn reconfigured(
    _display: CGDirectDisplayID,
    flags: CGDisplayChangeSummaryFlags,
    handler: *mut c_void,
) {
    // The system calls once before a change and once after it, for each
    // display it touches; only the calls after it see the new layout.
    if flags.contains(CGDisplayChangeSummaryFlags::BeginConfigurationFlag) {
        return;
    }
    // SAFETY: the handler is the one `DisplayWatch::new` registered.
    let handler = unsafe { &mut *handler.cast::<Handler>() };
    handler();
}
