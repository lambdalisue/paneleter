use paneleter_core::Rect;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Outline {
    pub frame: Rect,
    pub corner_radius: f64,
    pub line_width: f64,
    pub path_inset: f64,
}

pub(crate) fn outline(window: Rect, focused: bool, native_radius: f64) -> Option<Outline> {
    if window.w <= 0 || window.h <= 0 {
        return None;
    }
    let frame = Rect {
        x: window.x.saturating_sub(3),
        y: window.y.saturating_sub(3),
        w: window.w.saturating_add(6),
        h: window.h.saturating_add(6),
    };
    let line_width = if focused { 3. } else { 2. };
    let radius = native_radius
        .max(0.)
        .min(f64::from(window.w.min(window.h)) / 2.);
    Some(Outline {
        frame,
        corner_radius: radius + line_width / 2.,
        line_width,
        path_inset: 3. - line_width / 2.,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use paneleter_core::Rect;

    #[test]
    fn the_stroke_follows_the_native_corner_at_either_focus_strength() {
        let window = Rect {
            x: 100,
            y: 200,
            w: 600,
            h: 400,
        };
        for focused in [true, false] {
            let border = outline(window, focused, 9.).unwrap();
            let corner_x = f64::from(border.frame.x) + border.path_inset + border.corner_radius;
            assert_eq!(corner_x, f64::from(window.x) + 9.);
            assert_eq!(border.corner_radius - border.line_width / 2., 9.);
            assert_eq!(border.path_inset + border.line_width / 2., 3.);
        }
    }

    #[test]
    fn different_native_corner_radii_are_preserved() {
        let window = Rect {
            x: 0,
            y: 0,
            w: 600,
            h: 400,
        };
        for radius in [0., 9., 16.] {
            let border = outline(window, false, radius).unwrap();
            assert_eq!(border.corner_radius - border.line_width / 2., radius);
        }
    }

    #[test]
    fn the_outline_surrounds_the_window_without_square_corners() {
        let window = Rect {
            x: -1890,
            y: -410,
            w: 1890,
            h: 1000,
        };
        let border = outline(window, false, 9.).unwrap();
        assert!(border.frame.x < window.x && border.frame.y < window.y);
        assert!(border.frame.w > window.w && border.frame.h > window.h);
        assert!(border.corner_radius > border.line_width);
        assert!(
            border.line_width >= 2.,
            "inactive placement must remain legible"
        );
        assert!(outline(window, true, 9.).unwrap().line_width > border.line_width);
    }

    #[test]
    fn invalid_frames_are_hidden_and_small_corners_are_clamped() {
        assert!(
            outline(
                Rect {
                    x: 0,
                    y: 0,
                    w: 0,
                    h: 100
                },
                true,
                9.
            )
            .is_none()
        );
        let border = outline(
            Rect {
                x: 0,
                y: 0,
                w: 8,
                h: 6,
            },
            true,
            9.,
        )
        .unwrap();
        assert!(border.corner_radius <= f64::from(border.frame.h) / 2.);
    }
}
