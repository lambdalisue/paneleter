//! How the Spaces the window server reports become Spaces of the core.
//!
//! Displays and windows go through the same rule, so a window always lands
//! on a Space some display has, whatever the window server could be read for.

use paneleter_core::{DisplayId, DisplayInfo, Rect, SpaceId};

/// The core's Space for display `display`, showing window server Space
/// `shown` when that could be read.
///
/// With "Displays have separate Spaces" turned off, every display shows the
/// same window server Space, yet each display still has panels of its own.
pub fn display_space(shown: Option<u64>, display: u32) -> SpaceId {
    match shown {
        // The window server numbers Spaces from a small counter, so the low
        // half is free for the display.
        Some(space) => SpaceId(space << 32 | u64::from(display)),
        None => SpaceId(u64::from(display)),
    }
}

/// The display component of a platform Space key, including hidden Spaces.
pub fn display_of_space(space: SpaceId) -> DisplayId {
    DisplayId(space.0 & u64::from(u32::MAX))
}

/// The window server Space a display was showing when `display_space`
/// gave it `space`.
pub fn shown_space(space: SpaceId) -> Option<u64> {
    Some(space.0 >> 32).filter(|shown| *shown != 0)
}

/// The core's Space for a window on window server Spaces `spaces`, lying on
/// display `display` that shows `shown`. A window on several Spaces counts
/// as on the one shown.
pub fn window_space(spaces: &[u64], shown: Option<u64>, display: u32) -> SpaceId {
    let space = shown.and_then(|shown| {
        if spaces.is_empty() || spaces.contains(&shown) {
            Some(shown)
        } else {
            spaces.first().copied()
        }
    });
    display_space(space, display)
}

/// Confirm membership without geometry only when one native Space maps to
/// exactly one display. Shared and sticky Spaces still require a frame.
fn unique_window_space(
    spaces: &[u64],
    shown: impl IntoIterator<Item = SpaceId>,
) -> Option<SpaceId> {
    let [native] = spaces else {
        return None;
    };
    let mut candidates = shown
        .into_iter()
        .filter(|space| shown_space(*space) == Some(*native));
    let first = candidates.next()?;
    candidates.all(|space| space == first).then_some(first)
}

/// Prefer an observed frame. Without one, only the complete set of currently
/// shown display Spaces can prove membership; cached window locations cannot.
pub fn observed_window_space(
    spaces: &[u64],
    displays: &[DisplayInfo],
    frame: Option<Rect>,
) -> Option<SpaceId> {
    observe_window_space(spaces, displays, frame).confirmed()
}

pub(crate) enum WindowSpaceObservation {
    Confirmed(SpaceId),
    Transitioning,
    Unavailable,
}

impl WindowSpaceObservation {
    pub(crate) fn confirmed(self) -> Option<SpaceId> {
        match self {
            Self::Confirmed(space) => Some(space),
            Self::Transitioning | Self::Unavailable => None,
        }
    }
}

pub(crate) fn observe_window_space(
    spaces: &[u64],
    displays: &[DisplayInfo],
    frame: Option<Rect>,
) -> WindowSpaceObservation {
    if spaces.is_empty() {
        return WindowSpaceObservation::Unavailable;
    }
    if let Some(frame) = frame {
        let x = 2 * i64::from(frame.x) + i64::from(frame.w);
        let y = 2 * i64::from(frame.y) + i64::from(frame.h);
        if let Some(display) = displays.iter().find(|display| {
            let d = display.frame;
            2 * i64::from(d.x) <= x
                && x < 2 * (i64::from(d.x) + i64::from(d.w))
                && 2 * i64::from(d.y) <= y
                && y < 2 * (i64::from(d.y) + i64::from(d.h))
        }) {
            let Ok(id) = u32::try_from(display.id.0) else {
                return WindowSpaceObservation::Unavailable;
            };
            let shown = shown_space(display.space);
            // Native membership can lag behind AX geometry during a display
            // move. A Space shown elsewhere cannot also be a hidden Space here.
            if !shown.is_some_and(|shown| spaces.contains(&shown))
                && displays.iter().any(|other| {
                    other.id != display.id
                        && shown_space(other.space).is_some_and(|space| spaces.contains(&space))
                })
            {
                return WindowSpaceObservation::Transitioning;
            }
            return WindowSpaceObservation::Confirmed(window_space(spaces, shown, id));
        }
    }
    unique_window_space(spaces, displays.iter().map(|display| display.space))
        .map(WindowSpaceObservation::Confirmed)
        .unwrap_or(WindowSpaceObservation::Unavailable)
}

#[cfg(test)]
mod tests;
