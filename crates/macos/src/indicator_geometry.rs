use paneleter_core::{BorderColor, BorderConfig, Rect};

pub(crate) fn overview_visible(
    owner: &str,
    layer: i64,
    alpha: f64,
    frame: Rect,
    displays: &[Rect],
) -> bool {
    // Mission Control's Dock surface is at level 18. The ordinary Dock also
    // has a screen-sized surface, at level 20, and must not hide outlines.
    owner == "Dock"
        && layer == 18
        && alpha > 0.
        && displays.iter().any(|display| {
            display.w > 0
                && display.h > 0
                && frame.x <= display.x
                && frame.y <= display.y
                && i64::from(frame.x) + i64::from(frame.w)
                    >= i64::from(display.x) + i64::from(display.w)
                && i64::from(frame.y) + i64::from(frame.h)
                    >= i64::from(display.y) + i64::from(display.h)
        })
}

#[cfg(test)]
mod overview_tests {
    use super::*;

    const DISPLAY: Rect = Rect {
        x: -960,
        y: 0,
        w: 960,
        h: 720,
    };

    #[test]
    fn the_docks_full_screen_overview_hides_placement_outlines() {
        assert!(overview_visible("Dock", 18, 1., DISPLAY, &[DISPLAY]));
        assert!(overview_visible(
            "Dock",
            18,
            1.,
            Rect {
                x: -1920,
                w: 1920,
                ..DISPLAY
            },
            &[DISPLAY]
        ));
    }

    #[test]
    fn the_ordinary_dock_wallpaper_and_other_windows_do_not_hide_outlines() {
        for (owner, layer, alpha, frame) in [
            ("Dock", 20, 1., DISPLAY),
            ("Dock", -2147483624, 1., DISPLAY),
            ("Other", 18, 1., DISPLAY),
            ("Dock", 18, 0., DISPLAY),
            ("Dock", 18, 1., Rect { w: 959, ..DISPLAY }),
        ] {
            assert!(!overview_visible(owner, layer, alpha, frame, &[DISPLAY]));
        }
        assert!(!overview_visible("Dock", 18, 1., DISPLAY, &[]));
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Outline {
    pub frame: Rect,
    pub corner_radius: f64,
    pub line_width: f64,
    pub path_inset: f64,
    pub halo_width: f64,
    pub color: BorderColor,
    pub contrast_color: BorderColor,
    pub opacity: f64,
}

pub(crate) fn outline(
    window: Rect,
    focused: bool,
    native_radius: f64,
    config: &BorderConfig,
) -> Option<Outline> {
    config.validate().ok()?;
    let line_width = if focused {
        config.focused_width
    } else {
        config.unfocused_width
    };
    if !config.enabled || line_width == 0. || config.opacity == 0. {
        return None;
    }
    let padding = (config.offset
        + config.focused_width.max(config.unfocused_width)
        + config.contrast_width
        + 1.)
        .ceil() as i32;
    if window.w <= 0 || window.h <= 0 {
        return None;
    }
    let frame = Rect {
        x: window.x.saturating_sub(padding),
        y: window.y.saturating_sub(padding),
        w: window.w.saturating_add(2 * padding),
        h: window.h.saturating_add(2 * padding),
    };
    let radius = config
        .corner_radius
        .resolve(native_radius)
        .max(0.)
        .min(f64::from(window.w.min(window.h)) / 2.);
    Some(Outline {
        frame,
        corner_radius: radius + config.offset + line_width / 2.,
        line_width,
        path_inset: f64::from(padding) - config.offset - line_width / 2.,
        halo_width: line_width + 2. * config.contrast_width,
        color: if focused {
            config.focused_color
        } else {
            config.unfocused_color
        },
        contrast_color: config.contrast_color,
        opacity: config.opacity,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn outline(window: Rect, focused: bool, radius: f64) -> Option<Outline> {
        super::outline(window, focused, radius, &BorderConfig::default())
    }
    use paneleter_core::Rect;

    #[test]
    fn inactive_borders_are_prominent_and_the_contrast_edge_is_not_clipped() {
        for focused in [false, true] {
            let style = outline(
                Rect {
                    x: 0,
                    y: 0,
                    w: 800,
                    h: 600,
                },
                focused,
                16.,
            )
            .unwrap();
            assert!(style.line_width >= 4.);
            assert!(style.halo_width > style.line_width);
            assert!(style.path_inset >= style.halo_width / 2. + 1.);
        }
    }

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
            assert_eq!(border.path_inset + border.line_width / 2., 8.);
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

pub(crate) fn surface_size_changed(old: Rect, new: Rect, old_scale: f64, new_scale: f64) -> bool {
    old.w != new.w || old.h != new.h || old_scale != new_scale
}

#[cfg(test)]
mod surface_tests {
    use super::*;
    #[test]
    fn moving_keeps_the_surface_but_resizing_and_display_scale_recreate_it() {
        let old = Rect {
            x: 0,
            y: 0,
            w: 800,
            h: 600,
        };
        assert!(!surface_size_changed(
            old,
            Rect {
                x: 120,
                y: 40,
                ..old
            },
            1.,
            1.
        ));
        assert!(surface_size_changed(old, Rect { w: 1200, ..old }, 1., 1.));
        assert!(surface_size_changed(old, old, 1., 2.));
    }
}

#[cfg(test)]
mod configurable_tests {
    use super::*;
    use paneleter_core::DaemonConfig;

    #[test]
    fn custom_width_offset_and_radius_preserve_the_window_corner_center() {
        let config: DaemonConfig = r##"
[borders]
focused_color="#12345680"
focused_width=12.5
contrast_width=3.0
offset=4.0
corner_radius=16.0
opacity=0.5
"##
        .parse()
        .unwrap();
        let window = Rect {
            x: 100,
            y: 200,
            w: 600,
            h: 400,
        };
        let style = outline(window, true, 9., &config.borders).unwrap();
        assert_eq!(style.line_width, 12.5);
        assert_eq!(style.halo_width, 18.5);
        assert_eq!(style.color.components(), [0x12, 0x34, 0x56, 0x80]);
        assert_eq!(style.opacity, 0.5);
        let corner = f64::from(style.frame.x) + style.path_inset + style.corner_radius;
        assert_eq!(corner, f64::from(window.x) + 16.);
        assert!(style.path_inset >= style.halo_width / 2. + 1.);
    }

    #[test]
    fn zero_width_hides_only_its_focus_state_and_opacity_hides_both() {
        let config: DaemonConfig = "[borders]\nunfocused_width=0".parse().unwrap();
        let window = Rect {
            x: 0,
            y: 0,
            w: 600,
            h: 400,
        };
        assert!(outline(window, false, 9., &config.borders).is_none());
        assert!(outline(window, true, 9., &config.borders).is_some());
        let invisible = DaemonConfig {
            borders: paneleter_core::BorderConfig {
                opacity: 0.,
                ..config.borders
            },
            ..Default::default()
        };
        assert!(outline(window, true, 9., &invisible.borders).is_none());
    }
}
