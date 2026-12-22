use super::*;

const DISPLAY: u32 = 1;

#[test]
fn displays_sharing_one_space_get_spaces_of_their_own() {
    assert_ne!(display_space(Some(7), 1), display_space(Some(7), 2));
}

#[test]
fn spaces_of_one_display_stay_apart() {
    assert_ne!(display_space(Some(7), 1), display_space(Some(8), 1));
}

#[test]
fn a_display_whose_space_cannot_be_read_counts_as_one_space() {
    assert_eq!(display_space(None, DISPLAY), display_space(None, DISPLAY));
    assert_ne!(display_space(None, 1), display_space(None, 2));
}

#[test]
fn a_window_on_several_spaces_counts_as_on_the_one_shown() {
    assert_eq!(
        window_space(&[3, 5, 9], Some(5), DISPLAY),
        display_space(Some(5), DISPLAY)
    );
}

#[test]
fn a_window_on_no_shown_space_counts_as_on_its_first() {
    assert_eq!(
        window_space(&[3, 5], Some(9), DISPLAY),
        display_space(Some(3), DISPLAY)
    );
}

#[test]
fn a_window_whose_spaces_cannot_be_read_counts_as_on_the_shown_one() {
    assert_eq!(
        window_space(&[], Some(9), DISPLAY),
        display_space(Some(9), DISPLAY)
    );
}

#[test]
fn a_window_on_a_display_whose_space_cannot_be_read_shares_that_display_space() {
    assert_eq!(
        window_space(&[3, 5], None, DISPLAY),
        display_space(None, DISPLAY)
    );
}

#[test]
fn the_shown_space_comes_back_out_of_a_display_space() {
    assert_eq!(shown_space(display_space(Some(7), DISPLAY)), Some(7));
}

#[test]
fn a_display_space_made_without_a_shown_space_gives_none_back() {
    assert_eq!(shown_space(display_space(None, DISPLAY)), None);
}

#[test]
fn a_native_space_identifies_its_display_without_an_ax_frame() {
    let source = display_space(Some(10), 1);
    let destination = display_space(Some(20), 2);
    assert_eq!(
        unique_window_space(&[20], [source, destination]),
        Some(destination)
    );
    assert_eq!(
        unique_window_space(&[20], [destination, destination]),
        Some(destination)
    );
}

#[test]
fn shared_spaces_need_geometry_to_identify_the_display() {
    assert_eq!(
        unique_window_space(&[7], [display_space(Some(7), 1), display_space(Some(7), 2)]),
        None
    );
}

#[test]
fn unknown_missing_and_multiple_memberships_are_not_confirmed() {
    let known = [display_space(Some(10), 1), display_space(Some(20), 2)];
    for spaces in [vec![], vec![99], vec![10, 20]] {
        assert_eq!(unique_window_space(&spaces, known), None);
    }
}

fn observed_displays(shared: bool) -> Vec<paneleter_core::DisplayInfo> {
    (1..=2)
        .map(|id| paneleter_core::DisplayInfo {
            id: paneleter_core::DisplayId(id),
            name: format!("display-{id}"),
            frame: paneleter_core::Rect {
                x: (id as i32 - 1) * 1000,
                y: 0,
                w: 1000,
                h: 800,
            },
            bounds: paneleter_core::Rect {
                x: (id as i32 - 1) * 1000,
                y: 0,
                w: 1000,
                h: 800,
            },
            space: display_space(Some(if shared { 8 } else { id * 10 }), id as u32),
        })
        .collect()
}

#[test]
fn a_hidden_shared_space_uses_current_geometry_and_cannot_be_inferred_without_it() {
    let displays = observed_displays(true);
    let moved = paneleter_core::Rect {
        x: 100,
        y: 100,
        w: 400,
        h: 300,
    };
    assert_eq!(
        observed_window_space(&[7], &displays, Some(moved)),
        Some(display_space(Some(7), 1))
    );
    assert_eq!(observed_window_space(&[7], &displays, None), None);
}

#[test]
fn a_frame_on_another_display_does_not_create_a_hidden_copy_of_a_shown_space() {
    let displays = observed_displays(false);
    let target = Rect {
        x: 1100,
        y: 100,
        w: 400,
        h: 300,
    };
    assert_eq!(observed_window_space(&[10], &displays, Some(target)), None);
    assert!(matches!(
        observe_window_space(&[10], &displays, Some(target)),
        WindowSpaceObservation::Transitioning
    ));
    assert_eq!(
        observed_window_space(&[20], &displays, Some(target)),
        Some(display_space(Some(20), 2))
    );
    assert_eq!(
        observed_window_space(&[99], &displays, Some(target)),
        Some(display_space(Some(99), 2))
    );
}

#[test]
fn visible_native_membership_still_works_when_ax_geometry_is_missing() {
    assert_eq!(
        observed_window_space(&[20], &observed_displays(false), None),
        Some(display_space(Some(20), 2))
    );
    assert_eq!(
        observed_window_space(&[8], &observed_displays(true), None),
        None
    );
}

#[test]
fn a_space_key_keeps_its_display_identity_when_spaces_are_shared_or_hidden() {
    for shown in [None, Some(7), Some(99)] {
        assert_eq!(
            display_of_space(display_space(shown, 2)),
            paneleter_core::DisplayId(2)
        );
    }
}
