use paneleter_core::{Point, Rect};

/// A window as the window server lists it, front to back.
pub(crate) struct Stacked {
    pub number: u32,
    pub pid: Option<u32>,
    pub layer: i64,
    pub alpha: f64,
    pub frame: Rect,
}

/// The window an activation-key press at `point` grabs, by its window number.
///
/// A menu or floating panel in front keeps the click, so only an ordinary
/// window that is frontmost under the pointer is grabbed. Paneleter's own
/// windows, invisible ones, and windows of a higher layer that cover a whole
/// display, such as a notification overlay, do not take the pointer and are
/// looked through.
pub(crate) fn grab_target(
    windows: &[Stacked],
    point: Point,
    own: u32,
    displays: &[Rect],
) -> Option<u32> {
    windows
        .iter()
        .filter(|window| window.frame.contains(point))
        .find(|window| {
            window.pid != Some(own)
                && window.alpha > 0.
                && !(window.layer > 0 && displays.iter().any(|d| covers(window.frame, *d)))
        })
        .filter(|window| window.layer == 0)
        .map(|window| window.number)
}

fn covers(outer: Rect, inner: Rect) -> bool {
    outer.x <= inner.x
        && outer.y <= inner.y
        && outer.x + outer.w >= inner.x + inner.w
        && outer.y + outer.h >= inner.y + inner.h
}

#[cfg(test)]
mod tests;
