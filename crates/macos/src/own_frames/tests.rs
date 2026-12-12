use super::*;

fn rect(x: i32, y: i32, w: i32, h: i32) -> Rect {
    Rect { x, y, w, h }
}

const APPLIED: Rect = Rect {
    x: 0,
    y: 0,
    w: 600,
    h: 900,
};

#[test]
fn a_window_never_changed_by_paneleter_is_moved_by_the_user() {
    let mut own = OwnFrames::<u32>::default();
    assert!(!own.is_own(&1, APPLIED));
}

#[test]
fn every_notification_while_the_window_keeps_the_applied_frame_is_paneleters() {
    let mut own = OwnFrames::default();
    own.record(1, APPLIED);
    assert!(own.is_own(&1, APPLIED));
    assert!(own.is_own(&1, APPLIED));
}

#[test]
fn a_frame_other_than_the_applied_one_is_the_users() {
    let mut own = OwnFrames::default();
    own.record(1, APPLIED);
    assert!(!own.is_own(&1, rect(10, 0, 600, 900)));
}

#[test]
fn once_the_user_has_moved_the_window_even_the_applied_frame_is_the_users() {
    let mut own = OwnFrames::default();
    own.record(1, APPLIED);
    own.is_own(&1, rect(10, 0, 600, 900));
    assert!(!own.is_own(&1, APPLIED));
}

#[test]
fn records_are_kept_per_window() {
    let mut own = OwnFrames::default();
    own.record(1, APPLIED);
    assert!(!own.is_own(&2, APPLIED));
    assert!(own.is_own(&1, APPLIED));
}

#[test]
fn a_forgotten_window_is_moved_by_the_user() {
    let mut own = OwnFrames::default();
    own.record(1, APPLIED);
    own.forget(&1);
    assert!(!own.is_own(&1, APPLIED));
}
