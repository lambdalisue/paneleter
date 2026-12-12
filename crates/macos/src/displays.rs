use objc2::MainThreadMarker;
use objc2_app_kit::NSScreen;
use objc2_core_graphics::{CGDirectDisplayID, CGDisplayBounds, CGError, CGGetActiveDisplayList};
use objc2_foundation::{NSNumber, ns_string};
use paneleter_core::{DisplayId, DisplayInfo, Rect, SpaceId};

/// The displays in use, with their frames in the global coordinates windows
/// use. AppKit must be asked for the names, so this runs on the main thread.
///
/// Spaces are not told apart yet: each display counts as showing one Space,
/// numbered after the display.
pub fn displays(mtm: MainThreadMarker) -> Vec<DisplayInfo> {
    let mut ids = [0 as CGDirectDisplayID; 32];
    let mut count = 0;
    let error = unsafe { CGGetActiveDisplayList(ids.len() as u32, ids.as_mut_ptr(), &mut count) };
    if error != CGError::Success {
        return Vec::new();
    }
    let names: Vec<(CGDirectDisplayID, String)> = NSScreen::screens(mtm)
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
            ))
        })
        .collect();
    ids[..count as usize]
        .iter()
        .map(|&id| {
            let bounds = CGDisplayBounds(id);
            DisplayInfo {
                id: DisplayId(u64::from(id)),
                name: names
                    .iter()
                    .find(|(number, _)| *number == id)
                    .map(|(_, name)| name.clone())
                    .unwrap_or_default(),
                frame: Rect {
                    x: bounds.origin.x.round() as i32,
                    y: bounds.origin.y.round() as i32,
                    w: bounds.size.width.round() as i32,
                    h: bounds.size.height.round() as i32,
                },
                space: SpaceId(u64::from(id)),
            }
        })
        .collect()
}
