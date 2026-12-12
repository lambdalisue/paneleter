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
