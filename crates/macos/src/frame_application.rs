use paneleter_core::Rect;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Property {
    Size,
    Position,
}

pub(crate) fn without_enhanced_ui<T>(
    enabled: bool,
    mut set: impl FnMut(bool),
    operation: impl FnOnce() -> T,
) -> T {
    struct Restore<F: FnMut(bool)>(F);
    impl<F: FnMut(bool)> Drop for Restore<F> {
        fn drop(&mut self) {
            (self.0)(true);
        }
    }
    if enabled {
        set(false);
        let _restore = Restore(set);
        operation()
    } else {
        operation()
    }
}

pub(crate) fn needs_resize(current: Option<Rect>, target: Rect) -> bool {
    current.is_none_or(|current| current.w != target.w || current.h != target.h)
}

#[derive(Clone, Copy)]
pub(crate) struct FrameRetry {
    requested: Rect,
    applied: Rect,
}

impl FrameRetry {
    pub(crate) fn new(requested: Rect, applied: Option<Rect>, transitioning: bool) -> Option<Self> {
        let applied = applied?;
        (applied != requested || transitioning).then_some(Self { requested, applied })
    }

    pub(crate) fn requested(self) -> Rect {
        self.requested
    }

    pub(crate) fn target(self, current: Option<Rect>, placement: Option<Rect>) -> Option<Rect> {
        (current == Some(self.applied) && placement == Some(self.requested))
            .then_some(self.requested)
    }
}

pub(crate) fn apply_frame(
    target: Rect,
    mut write: impl FnMut(Property, Rect),
    mut read: impl FnMut() -> Option<Rect>,
) -> Option<Rect> {
    write(Property::Size, target);
    write(Property::Position, target);
    write(Property::Size, target);
    let applied = read()?;
    // Some applications do not accept the move while the first resize is
    // settling. A second position write follows the final size write, but
    // a size constraint never causes an unbounded retry loop.
    if applied.x != target.x || applied.y != target.y {
        write(Property::Position, target);
        read()
    } else {
        Some(applied)
    }
}

/// Space membership must be observed even when the frame readback failed.
/// An unconfirmed move cannot replace the last observed membership.
pub(crate) fn apply_and_observe_space(
    previous: paneleter_core::SpaceId,
    apply: impl FnOnce() -> Option<Rect>,
    observe: impl FnOnce(Option<Rect>) -> Option<paneleter_core::SpaceId>,
) -> (Option<Rect>, paneleter_core::SpaceId) {
    let applied = apply();
    let space = observe(applied).unwrap_or(previous);
    (applied, space)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[test]
    fn only_a_different_or_unknown_size_needs_a_resize() {
        let current = Rect {
            x: 0,
            y: 0,
            w: 588,
            h: 888,
        };
        let moved = Rect {
            x: 12,
            y: 12,
            ..current
        };
        assert!(!needs_resize(Some(current), moved));
        assert!(needs_resize(Some(current), Rect { w: 600, ..moved }));
        assert!(needs_resize(Some(current), Rect { h: 900, ..moved }));
        assert!(needs_resize(None, moved));
    }

    #[test]
    fn enhanced_ui_is_suspended_only_during_frame_application() {
        let enabled = Cell::new(true);
        let result = without_enhanced_ui(
            true,
            |value| enabled.set(value),
            || {
                assert!(!enabled.get());
                42
            },
        );
        assert_eq!(result, 42);
        assert!(enabled.get());
    }

    #[test]
    fn disabled_enhanced_ui_is_left_alone() {
        without_enhanced_ui(false, |_| panic!("must not change the setting"), || ());
    }

    #[test]
    fn enhanced_ui_is_restored_when_frame_application_fails() {
        let enabled = Cell::new(true);
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            without_enhanced_ui(true, |value| enabled.set(value), || panic!("failed"));
        }));
        assert!(result.is_err());
        assert!(enabled.get());
    }

    #[test]
    fn retries_the_position_after_a_resize_has_finished() {
        let initial = Rect {
            x: 1288,
            y: 43,
            w: 2544,
            h: 2105,
        };
        let target = Rect {
            x: 12,
            y: 1100,
            w: 1268,
            h: 1048,
        };
        let current = Cell::new(initial);
        let position_calls = Cell::new(0);
        let applied = apply_frame(
            target,
            |property, frame| {
                let mut now = current.get();
                match property {
                    Property::Size => {
                        now.w = frame.w;
                        now.h = frame.h;
                    }
                    Property::Position => {
                        let count = position_calls.get() + 1;
                        position_calls.set(count);
                        if count > 1 {
                            now.x = frame.x;
                            now.y = frame.y;
                        }
                    }
                }
                current.set(now);
            },
            || Some(current.get()),
        );
        assert_eq!(applied, Some(target));
        assert_eq!(position_calls.get(), 2);
    }

    #[test]
    fn finishes_resizing_after_the_destination_display_is_observed() {
        let target = Rect {
            x: -1870,
            y: -251,
            w: 1850,
            h: 3289,
        };
        let current = Cell::new(Rect {
            x: 20,
            y: 51,
            w: 3376,
            h: 2089,
        });
        let destination_observed = Cell::new(false);
        let mut write = |property, frame: Rect| {
            let mut now = current.get();
            match property {
                Property::Position => {
                    now.x = frame.x;
                    now.y = frame.y;
                }
                Property::Size => {
                    now.w = frame.w;
                    now.h = if destination_observed.get() {
                        frame.h
                    } else {
                        frame.h.min(2411)
                    };
                }
            }
            current.set(now);
        };
        let applied = apply_frame(target, &mut write, || Some(current.get()));
        assert_eq!(applied, Some(Rect { h: 2411, ..target }));
        let retry = FrameRetry::new(target, applied, false).unwrap();
        destination_observed.set(true);
        let target = retry.target(Some(current.get()), Some(target)).unwrap();
        let applied = apply_frame(target, &mut write, || Some(current.get()));
        assert_eq!(applied, Some(target));
    }

    #[test]
    fn a_deferred_retry_requires_the_same_frame_and_placement() {
        let target = Rect {
            x: -1870,
            y: -251,
            w: 1850,
            h: 3289,
        };
        let applied = Rect { h: 2411, ..target };
        let retry = FrameRetry::new(target, Some(applied), false).unwrap();
        assert_eq!(retry.requested(), target);
        assert_eq!(retry.target(Some(applied), Some(target)), Some(target));
        assert_eq!(retry.target(Some(target), Some(target)), None);
        assert_eq!(
            retry.target(Some(Rect { x: 100, ..applied }), Some(target)),
            None
        );
        assert_eq!(retry.target(None, Some(target)), None);
        assert_eq!(retry.target(Some(applied), None), None);
        assert_eq!(retry.target(Some(applied), Some(applied)), None);
        assert!(FrameRetry::new(target, Some(target), false).is_none());
        assert!(FrameRetry::new(target, None, false).is_none());
        let retry = FrameRetry::new(target, Some(target), true).unwrap();
        assert_eq!(retry.target(Some(target), Some(target)), Some(target));
    }

    #[test]
    fn a_size_constrained_window_is_not_retried_forever() {
        let current = Cell::new(Rect {
            x: 0,
            y: 0,
            w: 800,
            h: 600,
        });
        let calls = Cell::new(0);
        let applied = apply_frame(
            Rect {
                x: 20,
                y: 20,
                w: 300,
                h: 200,
            },
            |property, frame| {
                calls.set(calls.get() + 1);
                if property == Property::Position {
                    current.set(Rect {
                        x: frame.x,
                        y: frame.y,
                        ..current.get()
                    });
                }
            },
            || Some(current.get()),
        );
        assert_eq!(
            applied,
            Some(Rect {
                x: 20,
                y: 20,
                w: 800,
                h: 600
            })
        );
        assert!(calls.get() <= 4);
    }
}

#[cfg(test)]
mod space_confirmation_tests {
    use super::*;
    use paneleter_core::SpaceId;
    use std::cell::Cell;

    #[test]
    fn failed_frame_application_still_observes_the_actual_space() {
        let observed = Cell::new(false);
        let (frame, space) = apply_and_observe_space(
            SpaceId(10),
            || None,
            |frame| {
                assert!(frame.is_none());
                observed.set(true);
                Some(SpaceId(20))
            },
        );
        assert!(observed.get());
        assert!(frame.is_none());
        assert_eq!(space, SpaceId(20));
    }

    #[test]
    fn an_unobservable_move_keeps_the_last_confirmed_space() {
        let target = Rect {
            x: 1300,
            y: 50,
            w: 600,
            h: 400,
        };
        for applied in [None, Some(target)] {
            let (frame, space) = apply_and_observe_space(SpaceId(10), || applied, |_| None);
            assert_eq!(frame, applied);
            assert_eq!(space, SpaceId(10));
        }
    }
}
