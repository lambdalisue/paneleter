use objc2_core_foundation::{
    CFArray, CFBoolean, CFDictionary, CFNumber, CFRetained, CFString, CFType,
};
use objc2_core_graphics::{
    CGWindowListCopyWindowInfo, CGWindowListOption, kCGNullWindowID, kCGWindowAlpha,
    kCGWindowBounds, kCGWindowIsOnscreen, kCGWindowLayer, kCGWindowNumber, kCGWindowOwnerName,
    kCGWindowOwnerPID,
};
use paneleter_core::Rect;

pub(crate) struct OnScreenWindow {
    pub number: u32,
    pub pid: Option<u32>,
    pub owner: String,
    pub layer: i64,
    pub alpha: f64,
    pub onscreen: bool,
    pub frame: Rect,
}

pub(crate) fn on_screen_windows() -> Vec<OnScreenWindow> {
    windows(CGWindowListOption::OptionOnScreenOnly)
}

/// Window identities across all Spaces, including windows AX has not exposed.
pub(crate) fn window_owners() -> Option<std::collections::BTreeMap<u32, u32>> {
    let windows = CGWindowListCopyWindowInfo(CGWindowListOption::OptionAll, kCGNullWindowID)?;
    // SAFETY: CGWindowListCopyWindowInfo returns an array of dictionaries.
    let windows: CFRetained<CFArray<CFType>> = unsafe { CFRetained::cast_unchecked(windows) };
    Some(
        windows
            .into_iter()
            .filter_map(|value| {
                let value = dictionary(value)?;
                let number = value
                    .get(unsafe { kCGWindowNumber })?
                    .downcast::<CFNumber>()
                    .ok()?
                    .as_i64()?;
                let pid = value
                    .get(unsafe { kCGWindowOwnerPID })?
                    .downcast::<CFNumber>()
                    .ok()?
                    .as_i64()?;
                Some((u32::try_from(number).ok()?, u32::try_from(pid).ok()?))
            })
            .collect(),
    )
}

fn windows(options: CGWindowListOption) -> Vec<OnScreenWindow> {
    let Some(windows) = CGWindowListCopyWindowInfo(options, kCGNullWindowID) else {
        return Vec::new();
    };
    // SAFETY: window information is an array of Core Foundation objects.
    let windows: CFRetained<CFArray<CFType>> = unsafe { CFRetained::cast_unchecked(windows) };
    windows
        .into_iter()
        .filter_map(|window| {
            let window = dictionary(window)?;
            let number = u32::try_from(
                window
                    .get(unsafe { kCGWindowNumber })?
                    .downcast::<CFNumber>()
                    .ok()?
                    .as_i64()?,
            )
            .ok()?;
            let layer = window
                .get(unsafe { kCGWindowLayer })?
                .downcast::<CFNumber>()
                .ok()?
                .as_i64()?;
            let owner = window
                .get(unsafe { kCGWindowOwnerName })
                .and_then(|v| v.downcast::<CFString>().ok())
                .map(|s| s.to_string())
                .unwrap_or_default();
            let bounds = dictionary(window.get(unsafe { kCGWindowBounds })?)?;
            let number_at = |key| {
                bounds
                    .get(&CFString::from_static_str(key))?
                    .downcast::<CFNumber>()
                    .ok()?
                    .as_f64()
            };
            Some(OnScreenWindow {
                number,
                pid: window
                    .get(unsafe { kCGWindowOwnerPID })
                    .and_then(|value| value.downcast::<CFNumber>().ok())
                    .and_then(|value| value.as_i64())
                    .and_then(|pid| u32::try_from(pid).ok()),
                owner,
                layer,
                alpha: window
                    .get(unsafe { kCGWindowAlpha })
                    .and_then(|value| value.downcast::<CFNumber>().ok())
                    .and_then(|value| value.as_f64())
                    .unwrap_or(1.),
                onscreen: window
                    .get(unsafe { kCGWindowIsOnscreen })
                    .and_then(|value| value.downcast::<CFBoolean>().ok())
                    .is_some_and(|value| value.value()),
                frame: Rect {
                    x: number_at("X")?.round() as i32,
                    y: number_at("Y")?.round() as i32,
                    w: number_at("Width")?.round() as i32,
                    h: number_at("Height")?.round() as i32,
                },
            })
        })
        .collect()
}

fn dictionary(value: CFRetained<CFType>) -> Option<CFRetained<CFDictionary<CFString, CFType>>> {
    let value = value.downcast::<CFDictionary>().ok()?;
    // SAFETY: the window server keys these dictionaries by strings.
    Some(unsafe { CFRetained::cast_unchecked(value) })
}
