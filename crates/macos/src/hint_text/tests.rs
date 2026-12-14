use super::*;
use paneleter_core::{DisplayId, PanelArea, Rect, SpaceId};

const FRAME: Rect = Rect {
    x: 0,
    y: 0,
    w: 100,
    h: 100,
};

fn hotkeys(texts: &[&str]) -> Vec<Hotkey> {
    texts.iter().map(|text| text.parse().unwrap()).collect()
}

fn display(focus: &[&str], moves: &[&str]) -> DisplayHint {
    DisplayHint {
        display: DisplayId(2),
        frame: FRAME,
        direction: Direction::Left,
        focus: hotkeys(focus),
        moves: hotkeys(moves),
    }
}

#[test]
fn a_display_names_its_direction_and_shortcuts_in_menu_symbols() {
    assert_eq!(
        display_text(&display(&["alt-left"], &["ctrl-alt-left", "super-shift-h"])),
        HintText {
            title: "←".into(),
            lines: vec!["Focus\t⌥←".into(), "Move\t⌃⌥←   ⇧⌘H".into()],
        }
    );
}

#[test]
fn a_command_without_a_shortcut_is_left_out() {
    assert_eq!(display_text(&display(&[], &[])).lines, Vec::<String>::new());
}

#[test]
fn a_panel_names_its_number_alias_and_each_kind_of_shortcut() {
    let hint = PanelHint {
        area: PanelArea {
            display: DisplayId(1),
            space: SpaceId(1),
            number: 2,
            alias: Some("home".into()),
            frame: FRAME,
        },
        focused: false,
        focus: hotkeys(&["alt-home", "alt-l"]),
        moves: hotkeys(&["ctrl-alt-home"]),
        swaps: hotkeys(&["alt-shift-l"]),
    };
    assert_eq!(
        panel_text(&hint),
        HintText {
            title: "2 · home".into(),
            lines: vec![
                "Focus\t⌥Home   ⌥L".into(),
                "Move\t⌃⌥Home".into(),
                "Swap\t⌥⇧L".into(),
            ],
        }
    );
}
