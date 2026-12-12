use std::collections::BTreeMap;

use paneleter_core::Rect;

/// The frames paneleter last gave each window, so the notifications its own
/// changes cause can be told apart from the user's.
///
/// The system delivers a moved and a resized notification for one change,
/// sometimes several, and may adjust the frame it was asked for. So a frame
/// is recorded as the system reports it right after the change, and a
/// notification counts as paneleter's own while the window still has that
/// frame, however many notifications arrive.
#[derive(Debug, Clone)]
pub struct OwnFrames<K> {
    frames: BTreeMap<K, Rect>,
}

impl<K: Ord> Default for OwnFrames<K> {
    fn default() -> Self {
        OwnFrames {
            frames: BTreeMap::new(),
        }
    }
}

impl<K: Ord> OwnFrames<K> {
    /// Records `applied`, the frame `window` has after paneleter changed it.
    pub fn record(&mut self, window: K, applied: Rect) {
        self.frames.insert(window, applied);
    }

    /// Whether a notification about `window`, which now has `current`, was
    /// caused by paneleter. Once the window leaves the recorded frame, the
    /// record is dropped, so every later notification is the user's.
    pub fn is_own(&mut self, window: &K, current: Rect) -> bool {
        match self.frames.get(window) {
            Some(applied) if *applied == current => true,
            Some(_) => {
                self.frames.remove(window);
                false
            }
            None => false,
        }
    }

    pub fn forget(&mut self, window: &K) {
        self.frames.remove(window);
    }
}

#[cfg(test)]
mod tests;
