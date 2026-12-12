use paneleter_core::Rect;

/// AppKit coordinates start at the bottom left and increase upward.
#[derive(Clone, Copy)]
pub(crate) struct AppKitFrame {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

/// Converts the visible work area to the top-left coordinates AX uses.
pub(crate) fn work_area(display: Rect, full: AppKitFrame, visible: AppKitFrame) -> Rect {
    Rect {
        x: (f64::from(display.x) + visible.x - full.x).round() as i32,
        y: (f64::from(display.y) + full.h - (visible.y - full.y + visible.h)).round() as i32,
        w: visible.w.min(full.w).round() as i32,
        h: visible.h.min(full.h).round() as i32,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn appkit(x: f64, y: f64, w: f64, h: f64) -> AppKitFrame {
        AppKitFrame { x, y, w, h }
    }

    #[test]
    fn excludes_the_main_displays_menu_bar() {
        assert_eq!(
            work_area(
                Rect {
                    x: 0,
                    y: 0,
                    w: 5120,
                    h: 2160
                },
                appkit(0., 0., 5120., 2160.),
                appkit(0., 0., 5120., 2129.)
            ),
            Rect {
                x: 0,
                y: 31,
                w: 5120,
                h: 2129
            }
        );
    }

    #[test]
    fn a_rotated_display_with_negative_coordinates_excludes_its_menu_bar() {
        assert_eq!(
            work_area(
                Rect {
                    x: -1890,
                    y: -441,
                    w: 1890,
                    h: 3360
                },
                appkit(-1890., -759., 1890., 3360.),
                appkit(-1890., -759., 1890., 3329.)
            ),
            Rect {
                x: -1890,
                y: -410,
                w: 1890,
                h: 3329
            }
        );
    }

    #[test]
    fn excludes_a_dock_on_the_left_and_bottom() {
        assert_eq!(
            work_area(
                Rect {
                    x: 0,
                    y: 0,
                    w: 1200,
                    h: 900
                },
                appkit(0., 0., 1200., 900.),
                appkit(60., 50., 1140., 819.)
            ),
            Rect {
                x: 60,
                y: 31,
                w: 1140,
                h: 819
            }
        );
    }
}

pub(crate) fn exclude_menu_bar(mut work: Rect, display: Rect, bar: Rect) -> Rect {
    if bar.x == display.x
        && bar.y == display.y
        && bar.w == display.w
        && bar.h > 0
        && bar.h < display.h
    {
        // AX also keeps the title bar below the menu bar's separator.
        let top = bar.y.saturating_add(bar.h).saturating_add(1);
        let shift = top.saturating_sub(work.y).max(0).min(work.h);
        work.y += shift;
        work.h -= shift;
    }
    work
}

#[cfg(test)]
mod menu_tests {
    use super::*;

    #[test]
    fn a_secondary_menu_bar_is_excluded_even_when_appkit_reports_the_full_screen() {
        let display = Rect {
            x: -1890,
            y: -441,
            w: 1890,
            h: 3360,
        };
        let bar = Rect {
            x: -1890,
            y: -441,
            w: 1890,
            h: 30,
        };
        assert_eq!(
            exclude_menu_bar(display, display, bar),
            Rect {
                x: -1890,
                y: -410,
                w: 1890,
                h: 3329
            }
        );
    }

    #[test]
    fn the_menu_is_not_subtracted_twice_or_from_another_screen() {
        let display = Rect {
            x: 0,
            y: 0,
            w: 1200,
            h: 900,
        };
        let work = Rect {
            x: 0,
            y: 31,
            w: 1200,
            h: 869,
        };
        assert_eq!(
            exclude_menu_bar(
                work,
                display,
                Rect {
                    x: 0,
                    y: 0,
                    w: 1200,
                    h: 30
                }
            ),
            work
        );
        assert_eq!(
            exclude_menu_bar(
                display,
                display,
                Rect {
                    x: -1200,
                    y: 0,
                    w: 1200,
                    h: 30
                }
            ),
            display
        );
    }
}
