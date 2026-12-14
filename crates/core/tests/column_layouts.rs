use paneleter_core::{Gap, LayoutFile, Rect};
use std::collections::BTreeSet;

fn screen(w: i32, h: i32) -> Rect {
    Rect { x: 0, y: 0, w, h }
}

#[test]
fn an_empty_definition_file_provides_the_six_standard_layouts() {
    let file: LayoutFile = "".parse().unwrap();
    assert_eq!(file.layouts.len(), 6);
    for (name, panels) in [
        ("wide", 6),
        ("wide-center", 6),
        ("standard", 4),
        ("standard-left", 4),
        ("standard-right", 4),
        ("portrait", 3),
    ] {
        assert_eq!(file.layouts[name].panels.len(), panels);
    }
}

#[test]
fn standard_panels_are_named_after_the_keys_above_the_arrows() {
    let file: LayoutFile = "".parse().unwrap();
    let three = [
        ("insert", "1"),
        ("home", "2"),
        ("pageup", "3"),
        ("delete", "4"),
        ("end", "5"),
        ("pagedown", "6"),
    ];
    let two = [
        ("insert", "1"),
        ("pageup", "2"),
        ("delete", "3"),
        ("pagedown", "4"),
    ];
    for (name, aliases) in [
        ("wide", three.as_slice()),
        ("wide-center", three.as_slice()),
        ("standard", two.as_slice()),
        ("standard-left", two.as_slice()),
        ("standard-right", two.as_slice()),
    ] {
        let layout = &file.layouts[name];
        for &(alias, number) in aliases {
            assert_eq!(layout.panel(alias), layout.panel(number), "{name} {alias}");
            assert!(layout.panel(alias).is_some(), "{name} {alias}");
        }
        assert_eq!(layout.panel("home").is_some(), aliases.len() == 6);
    }
    assert!(
        file.layouts["portrait"]
            .panels
            .iter()
            .all(|panel| panel.alias.is_none())
    );
}

#[test]
fn weighted_columns_remove_actual_gaps_before_distributing_usable_space() {
    let file: LayoutFile = r#"
gap = { outer = 10, inner = 20 }
gravity = false
[layouts.work]
columns = [
 { weight = 1, panels = [{ weight = 1 }, { weight = 3 }] },
 { weight = 2, panels = [{ weight = 1 }] },
]
"#
    .parse()
    .unwrap();
    let areas = file.layouts["work"].areas(
        file.grid,
        file.gap,
        screen(940, 840),
        &BTreeSet::from([0, 1, 2]),
    );
    assert_eq!(
        areas[&0],
        Rect {
            x: 10,
            y: 10,
            w: 300,
            h: 200
        }
    );
    assert_eq!(
        areas[&1],
        Rect {
            x: 330,
            y: 10,
            w: 600,
            h: 820
        }
    );
    assert_eq!(
        areas[&2],
        Rect {
            x: 10,
            y: 230,
            w: 300,
            h: 600
        }
    );
}

#[test]
fn downward_expansion_keeps_width_top_and_panel_identity() {
    let file: LayoutFile = "gap = 0".parse().unwrap();
    let layout = &file.layouts["wide-center"];
    let occupied = BTreeSet::from([1]);
    let expanded = layout.areas(file.grid, file.gap, screen(1200, 800), &occupied);
    assert_eq!(
        expanded[&1],
        Rect {
            x: 300,
            y: 0,
            w: 600,
            h: 800
        }
    );
    let both = layout.areas(
        file.grid,
        file.gap,
        screen(1200, 800),
        &BTreeSet::from([1, 4]),
    );
    assert_eq!(
        both[&1],
        Rect {
            x: 300,
            y: 0,
            w: 600,
            h: 400
        }
    );
    assert_eq!(
        both[&4],
        Rect {
            x: 300,
            y: 400,
            w: 600,
            h: 400
        }
    );
}

#[test]
fn weighted_layouts_reject_nonpositive_nonfinite_and_reserved_definitions() {
    for weight in ["0", "-1", "nan", "inf"] {
        let text = format!("[layouts.work]\ncolumns=[{{weight={weight},panels=[{{weight=1}}]}}]");
        assert!(text.parse::<LayoutFile>().is_err(), "{weight}");
    }
    assert!(
        "[layouts.wide]\ncolumns=[{weight=1,panels=[{weight=1}]}]"
            .parse::<LayoutFile>()
            .is_err()
    );
    assert!("gravity = \"left\"".parse::<LayoutFile>().is_err());
}

#[test]
fn standard_defaults_have_visible_gaps() {
    let file: LayoutFile = "".parse().unwrap();
    assert_eq!(
        file.gap,
        Gap {
            outer: 20,
            inner: 16
        }
    );
}

#[test]
fn a_partial_gap_table_keeps_the_other_default() {
    let file: LayoutFile = "gap={inner=8}".parse().unwrap();
    assert_eq!(
        file.gap,
        Gap {
            outer: 20,
            inner: 8
        }
    );
}

#[test]
fn tiny_vertical_weights_do_not_change_panel_numbering_at_navigation_precision() {
    let file: LayoutFile = r#"
[layouts.work]
columns=[
 {weight=1,panels=[{weight=1e-12,alias="first"},{weight=1,alias="third"}]},
 {weight=1,panels=[{weight=1,alias="second"}]},
]
"#
    .parse()
    .unwrap();
    assert_eq!(file.layouts["work"].panel("second"), Some(1));
    assert_eq!(file.layouts["work"].panel("third"), Some(2));
}
