//! How the Spaces the window server reports become Spaces of the core.
//!
//! Displays and windows go through the same rule, so a window always lands
//! on a Space some display has, whatever the window server could be read for.

use paneleter_core::SpaceId;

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

#[cfg(test)]
mod tests;
