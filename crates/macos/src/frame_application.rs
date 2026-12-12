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

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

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
