use std::io::{Error, ErrorKind};

use super::*;

/// A file whose content is a number, and which rejects anything else.
#[derive(Debug, PartialEq, Eq)]
struct Number(u32);

impl std::str::FromStr for Number {
    type Err = String;

    fn from_str(src: &str) -> Result<Self, String> {
        src.trim()
            .parse()
            .map(Number)
            .map_err(|_| format!("`{}` is not a number", src.trim()))
    }
}

fn text(src: &str) -> std::io::Result<String> {
    Ok(src.to_owned())
}

fn missing() -> std::io::Result<String> {
    Err(Error::new(ErrorKind::NotFound, "gone"))
}

#[test]
fn a_file_read_for_the_first_time_is_applied() {
    let mut reload = Reload::default();
    assert_eq!(
        reload.take::<Number>(text("1")),
        Outcome::Changed(Number(1))
    );
}

#[test]
fn a_file_saved_unchanged_is_not_applied_again() {
    let mut reload = Reload::default();
    reload.take::<Number>(text("1"));
    assert_eq!(reload.take::<Number>(text("1")), Outcome::Same);
}

#[test]
fn a_changed_file_is_applied() {
    let mut reload = Reload::default();
    reload.take::<Number>(text("1"));
    assert_eq!(
        reload.take::<Number>(text("2")),
        Outcome::Changed(Number(2))
    );
}

#[test]
fn an_invalid_file_is_reported() {
    let mut reload = Reload::default();
    reload.take::<Number>(text("1"));
    assert_eq!(
        reload.take::<Number>(text("x")),
        Outcome::Failed("`x` is not a number".into())
    );
}

#[test]
fn the_same_problem_is_reported_once() {
    let mut reload = Reload::default();
    reload.take::<Number>(text("x"));
    assert_eq!(reload.take::<Number>(text("x")), Outcome::Same);
}

#[test]
fn a_file_put_back_as_it_was_applied_needs_nothing() {
    let mut reload = Reload::default();
    reload.take::<Number>(text("1"));
    reload.take::<Number>(text("x"));
    assert_eq!(reload.take::<Number>(text("1")), Outcome::Same);
}

#[test]
fn a_file_that_cannot_be_read_is_reported_once() {
    let mut reload = Reload::default();
    reload.take::<Number>(text("1"));
    assert_eq!(
        reload.take::<Number>(missing()),
        Outcome::Failed("cannot be read: gone".into())
    );
    assert_eq!(reload.take::<Number>(missing()), Outcome::Same);
}

#[test]
fn a_file_restored_after_it_could_not_be_read_needs_nothing_when_unchanged() {
    let mut reload = Reload::default();
    reload.take::<Number>(text("1"));
    reload.take::<Number>(missing());
    assert_eq!(reload.take::<Number>(text("1")), Outcome::Same);
}

#[test]
fn a_file_that_is_missing_from_the_start_is_reported() {
    let mut reload = Reload::default();
    assert_eq!(
        reload.take::<Number>(missing()),
        Outcome::Failed("cannot be read: gone".into())
    );
}

#[test]
fn nothing_is_applied_before_a_first_valid_read() {
    let mut reload = Reload::default();
    assert!(!reload.has_applied());
    reload.take::<Number>(text("x"));
    assert!(!reload.has_applied());
    reload.take::<Number>(text("1"));
    assert!(reload.has_applied());
}
