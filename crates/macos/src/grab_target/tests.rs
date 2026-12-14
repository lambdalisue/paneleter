use super::*;

const OWN: u32 = 1;
const DISPLAY: Rect = Rect {
    x: 0,
    y: 0,
    w: 5120,
    h: 2160,
};
const POINT: Point = Point { x: 500, y: 500 };

fn window(number: u32, layer: i64, frame: Rect) -> Stacked {
    Stacked {
        number,
        pid: Some(number + 100),
        layer,
        alpha: 1.,
        frame,
    }
}

fn editor() -> Stacked {
    window(
        7,
        0,
        Rect {
            x: 100,
            y: 100,
            w: 1600,
            h: 1000,
        },
    )
}

fn target(windows: &[Stacked]) -> Option<u32> {
    grab_target(windows, POINT, OWN, &[DISPLAY])
}

#[test]
fn the_frontmost_normal_window_under_the_pointer_is_grabbed() {
    assert_eq!(target(&[editor()]), Some(7));
}

#[test]
fn an_overlay_covering_the_whole_display_lets_the_grab_through() {
    assert_eq!(target(&[window(19, 21, DISPLAY), editor()]), Some(7));
}

#[test]
fn a_menu_or_floating_panel_under_the_pointer_keeps_the_click() {
    let menu = window(
        3,
        101,
        Rect {
            x: 400,
            y: 400,
            w: 300,
            h: 400,
        },
    );
    assert_eq!(target(&[menu, editor()]), None);
}

#[test]
fn invisible_windows_and_paneleters_own_are_passed_over() {
    let mut clear = window(4, 3, DISPLAY);
    clear.alpha = 0.;
    let mut own = window(5, 3, editor().frame);
    own.pid = Some(OWN);
    assert_eq!(target(&[clear, own, editor()]), Some(7));
}

#[test]
fn the_desktop_under_the_pointer_is_not_grabbed() {
    let desktop = || window(51, -2147483603, DISPLAY);
    assert_eq!(target(&[desktop(), editor()]), None);
    let point = Point { x: 3000, y: 1500 };
    assert_eq!(
        grab_target(&[editor(), desktop()], point, OWN, &[DISPLAY]),
        None
    );
}
