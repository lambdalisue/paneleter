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
