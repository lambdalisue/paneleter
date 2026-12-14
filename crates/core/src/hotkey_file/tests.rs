use super::*;
use crate::Direction;

fn parse(src: &str) -> Result<HotkeyFile, Error> {
    src.parse()
}

fn error(src: &str) -> String {
    parse(src)
        .expect_err("the file should be rejected")
        .to_string()
}

/// The file binding `hotkey` to `place 1`.
fn binding(hotkey: &str) -> String {
    format!("[bindings]\n\"{hotkey}\" = \"place 1\"\n")
}

fn hotkey(src: &str) -> Hotkey {
    src.parse().expect("the hotkey should parse")
}

fn hotkey_error(src: &str) -> String {
    src.parse::<Hotkey>()
        .expect_err("the hotkey should be rejected")
        .to_string()
}

fn command(src: &str) -> Request {
    src.parse().expect("the command should parse")
}

fn command_error(src: &str) -> String {
    src.parse::<Request>()
        .expect_err("the command should be rejected")
        .to_string()
}

fn chord(modifiers: &[Modifier], key: Key) -> Hotkey {
    Hotkey {
        modifiers: modifiers.iter().copied().collect(),
        key,
    }
}

const SPEC_EXAMPLE: &str = r#"
[bindings]
"cmd-alt-1" = "place 1"
"cmd-alt-2" = "place 2"
"cmd-alt-3" = "place 3"
"cmd-alt-m" = "place main"
"alt-left" = "focus left"
"ctrl-alt-left" = "focus display left"
"alt-shift-left" = "move left"
"ctrl-alt-shift-left" = "move display left"
"cmd-alt-shift-w" = "layout use work"
"cmd-alt-shift-f" = "layout use focus"
"#;

mod loading {
    use super::*;

    #[test]
    fn the_spec_example_loads() {
        let file = parse(SPEC_EXAMPLE).expect("the example should load");
        assert_eq!(file.bindings.len(), 10);
        assert_eq!(
            file.bindings[&chord(&[Modifier::Ctrl, Modifier::Alt, Modifier::Shift], Key::Left)],
            Request::MoveDisplay(Direction::Left)
        );
        assert_eq!(
            file.bindings[&chord(&[Modifier::Super, Modifier::Alt], Key::Char('m'))],
            Request::Place("main".into())
        );
    }

    #[test]
    fn an_empty_file_binds_nothing() {
        assert!(parse("").expect("should load").bindings.is_empty());
    }

    #[test]
    fn an_unknown_top_level_key_is_an_error() {
        assert!(error("bindngs = {}").contains("bindngs"));
    }

    #[test]
    fn a_command_that_is_not_a_string_is_an_error() {
        assert!(parse("[bindings]\n\"cmd-1\" = 1").is_err());
    }

    #[test]
    fn a_bad_hotkey_is_reported_under_its_key() {
        assert_eq!(
            error(&binding("cmd-hyper-1")),
            "`bindings.cmd-hyper-1` has an unknown modifier `hyper`"
        );
    }

    #[test]
    fn a_bad_command_is_reported_under_its_hotkey() {
        assert_eq!(
            error("[bindings]\n\"cmd-1\" = \"daemon\""),
            "`bindings.cmd-1` runs `daemon`, which is not a command for the daemon"
        );
    }

    #[test]
    fn the_same_chord_written_twice_is_an_error() {
        let src = "[bindings]\n\"cmd-alt-1\" = \"place 1\"\n\"alt-cmd-1\" = \"place 2\"";
        assert_eq!(
            error(src),
            "`bindings.cmd-alt-1` is the same hotkey as `bindings.alt-cmd-1`"
        );
    }
}

mod hotkeys {
    use super::*;

    #[test]
    fn modifiers_may_come_in_any_order() {
        assert_eq!(hotkey("ctrl-alt-a"), hotkey("alt-ctrl-a"));
    }

    #[test]
    fn cmd_is_super_and_opt_is_alt() {
        assert_eq!(hotkey("cmd-opt-a"), hotkey("super-alt-a"));
    }

    #[test]
    fn letters_and_digits_are_keys() {
        assert_eq!(hotkey("alt-z"), chord(&[Modifier::Alt], Key::Char('z')));
        assert_eq!(hotkey("alt-0"), chord(&[Modifier::Alt], Key::Char('0')));
    }

    #[test]
    fn function_keys_run_from_f1_to_f20() {
        assert_eq!(hotkey("f1"), chord(&[], Key::F(1)));
        assert_eq!(hotkey("f20"), chord(&[], Key::F(20)));
        assert_eq!(hotkey_error("f21"), "has an unknown key `f21`");
        assert_eq!(hotkey_error("f0"), "has an unknown key `f0`");
    }

    #[test]
    fn named_keys() {
        for (name, key) in [
            ("left", Key::Left),
            ("right", Key::Right),
            ("up", Key::Up),
            ("down", Key::Down),
            ("space", Key::Space),
            ("tab", Key::Tab),
            ("return", Key::Return),
            ("escape", Key::Escape),
            ("backspace", Key::Backspace),
            ("delete", Key::Delete),
            ("home", Key::Home),
            ("end", Key::End),
            ("pageup", Key::PageUp),
            ("pagedown", Key::PageDown),
        ] {
            assert_eq!(
                hotkey(&format!("ctrl-{name}")),
                chord(&[Modifier::Ctrl], key)
            );
        }
    }

    #[test]
    fn a_function_key_needs_no_modifier() {
        assert_eq!(hotkey("shift-f5"), chord(&[Modifier::Shift], Key::F(5)));
    }

    #[test]
    fn a_key_without_a_modifier_is_an_error() {
        assert_eq!(
            hotkey_error("a"),
            "needs a modifier other than `shift`, so it never takes a key away from typing"
        );
    }

    #[test]
    fn shift_alone_is_not_enough() {
        assert_eq!(
            hotkey_error("shift-left"),
            "needs a modifier other than `shift`, so it never takes a key away from typing"
        );
    }

    #[test]
    fn upper_case_is_an_error() {
        assert_eq!(hotkey_error("Cmd-A"), "must be written in lower case");
    }

    #[test]
    fn an_unknown_key_is_an_error() {
        assert_eq!(hotkey_error("cmd-enter"), "has an unknown key `enter`");
    }

    #[test]
    fn a_modifier_in_place_of_the_key_is_an_error() {
        assert_eq!(hotkey_error("cmd-alt"), "has an unknown key `alt`");
    }

    #[test]
    fn an_empty_part_is_an_error() {
        assert_eq!(hotkey_error("cmd--a"), "has an empty part");
        assert_eq!(hotkey_error(""), "has an empty part");
    }

    #[test]
    fn a_modifier_named_twice_is_an_error() {
        assert_eq!(hotkey_error("alt-opt-a"), "names `alt` twice");
    }
}

mod commands {
    use super::*;

    #[test]
    fn every_command_of_the_cli() {
        for (src, request) in [
            ("place 1", Request::Place("1".into())),
            ("place main", Request::Place("main".into())),
            ("move left", Request::Move(Direction::Left)),
            ("swap left", Request::Swap(Direction::Left)),
            ("swap panel home", Request::SwapPanel("home".into())),
            ("move right", Request::Move(Direction::Right)),
            ("move up", Request::Move(Direction::Up)),
            ("move down", Request::Move(Direction::Down)),
            ("move display left", Request::MoveDisplay(Direction::Left)),
            ("focus down", Request::Focus(Direction::Down)),
            ("focus display up", Request::FocusDisplay(Direction::Up)),
            ("layout use work", Request::LayoutUse("work".into())),
        ] {
            assert_eq!(command(src), request, "{src}");
        }
    }

    #[test]
    fn spaces_between_words_do_not_matter() {
        assert_eq!(
            command("  focus   display  up "),
            command("focus display up")
        );
    }

    #[test]
    fn a_missing_argument_is_an_error() {
        assert_eq!(command_error("place"), "runs `place`, which needs a panel");
        assert_eq!(
            command_error("move"),
            "runs `move`, which needs a direction"
        );
        assert_eq!(
            command_error("move display"),
            "runs `move display`, which needs a direction"
        );
        assert_eq!(
            command_error("layout use"),
            "runs `layout use`, which needs a layout"
        );
    }

    #[test]
    fn an_extra_argument_is_an_error() {
        assert_eq!(
            command_error("place 1 2"),
            "runs `place 1 2`, which has more words than it takes"
        );
    }

    #[test]
    fn an_unknown_direction_is_an_error() {
        assert_eq!(
            command_error("focus north"),
            "runs `focus north`, which names an unknown direction `north`"
        );
    }

    #[test]
    fn an_unknown_command_is_an_error() {
        assert_eq!(
            command_error("rotate left"),
            "runs `rotate left`, which is not a command for the daemon"
        );
        assert_eq!(
            command_error("layout list"),
            "runs `layout list`, which is not a command for the daemon"
        );
        assert_eq!(
            command_error(""),
            "runs ``, which is not a command for the daemon"
        );
    }
}

mod display {
    use super::*;

    fn shown(text: &str) -> String {
        text.parse::<Hotkey>()
            .expect("the hotkey should parse")
            .to_string()
    }

    #[test]
    fn a_hotkey_is_shown_as_it_is_written() {
        assert_eq!(shown("ctrl-alt-left"), "ctrl-alt-left");
        assert_eq!(shown("f5"), "f5");
        assert_eq!(shown("ctrl-pagedown"), "ctrl-pagedown");
    }

    #[test]
    fn modifiers_are_shown_in_one_order_by_their_first_names() {
        assert_eq!(shown("cmd-shift-opt-ctrl-a"), "ctrl-alt-shift-super-a");
    }
}

#[test]
fn insert_hotkeys_round_trip() {
    let file = parse("[bindings]\n\"ctrl-alt-insert\" = \"place 1\"").unwrap();
    assert_eq!(
        file.bindings.keys().next().unwrap().to_string(),
        "ctrl-alt-insert"
    );
}

#[test]
fn panel_focus_requires_exactly_one_panel_and_layout_next_takes_no_arguments() {
    assert!(command_error("focus panel").contains("needs a panel"));
    assert!(command_error("focus panel 1 2").contains("more words"));
    assert!(command_error("swap panel").contains("needs a panel"));
    assert!("layout next extra".parse::<Request>().is_err());
}

#[test]
fn stack_focus_rejects_missing_unknown_and_extra_directions() {
    for text in [
        "focus stack",
        "focus stack sideways",
        "focus stack next extra",
    ] {
        assert!(text.parse::<Request>().is_err());
    }
}
