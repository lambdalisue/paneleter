use paneleter_core::Rect;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Outline {
    pub frame: Rect,
    pub corner_radius: f64,
    pub line_width: f64,
}

pub(crate) fn outline(window: Rect, focused: bool) -> Option<Outline> {
    if window.w <= 0 || window.h <= 0 {
        return None;
    }
    let frame = Rect {
        x: window.x.saturating_sub(2),
        y: window.y.saturating_sub(2),
        w: window.w.saturating_add(4),
        h: window.h.saturating_add(4),
    };
    Some(Outline {
        frame,
        corner_radius: 12f64.min(f64::from(frame.w.min(frame.h)) / 2.),
        line_width: if focused { 2. } else { 1. },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use paneleter_core::Rect;

    #[test]
    fn the_outline_surrounds_the_window_without_square_corners() {
        let window = Rect {
            x: -1890,
            y: -410,
            w: 1890,
            h: 1000,
        };
        let border = outline(window, false).unwrap();
        assert!(border.frame.x < window.x && border.frame.y < window.y);
        assert!(border.frame.w > window.w && border.frame.h > window.h);
        assert!(border.corner_radius > border.line_width);
        assert!(outline(window, true).unwrap().line_width > border.line_width);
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
                true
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
        )
        .unwrap();
        assert!(border.corner_radius <= f64::from(border.frame.h) / 2.);
    }
}
