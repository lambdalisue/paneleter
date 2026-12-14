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
fn weighted_columns_and_rows_remove_actual_gaps_before_distributing_usable_space() {
    let file: LayoutFile = r#"
gap = { outer = 10, inner = 20 }
[layouts.work]
columns = [1, 2]
rows = [1, 3]
"#
    .parse()
    .unwrap();
    let areas = file.layouts["work"].areas(
        file.grid,
        file.gap,
        screen(940, 840),
        &BTreeSet::from([0, 1, 2, 3]),
    );
    let rect = |x, y, w, h| Rect { x, y, w, h };
    assert_eq!(areas[&0], rect(10, 10, 300, 200));
    assert_eq!(areas[&1], rect(330, 10, 600, 200));
    assert_eq!(areas[&2], rect(10, 230, 300, 600));
    assert_eq!(areas[&3], rect(330, 230, 600, 600));
}

#[test]
fn every_column_is_divided_by_the_same_rows() {
    let file: LayoutFile = "[layouts.work]\ncolumns = [1, 1, 1]\nrows = [1, 1, 1]"
        .parse()
        .unwrap();
    assert_eq!(file.layouts["work"].panels.len(), 9);
}

#[test]
fn panels_are_numbered_across_the_top_row_first() {
    let file: LayoutFile = r#"
gap = 0
[layouts.work]
columns = [1, 1]
rows = [1, 1]
"#
    .parse()
    .unwrap();
    let layout = &file.layouts["work"];
    let areas = layout.areas(
        file.grid,
        file.gap,
        screen(200, 100),
        &BTreeSet::from([0, 1, 2, 3]),
    );
    let corners: Vec<_> = (0..4).map(|i| (areas[&i].x, areas[&i].y)).collect();
    assert_eq!(corners, [(0, 0), (100, 0), (0, 50), (100, 50)]);
}

#[test]
fn aliases_name_panels_by_their_numbers() {
    let file: LayoutFile = r#"
[layouts.work]
columns = [2, 1]
rows = [1, 1]
aliases = { main = 1, below = 3 }
"#
    .parse()
    .unwrap();
    let layout = &file.layouts["work"];
    assert_eq!(layout.panel("main"), Some(0));
    assert_eq!(layout.panel("below"), Some(2));
    assert_eq!(layout.panels[0].alias.as_deref(), Some("main"));
    assert_eq!(layout.panels[1].alias, None);
}

#[test]
fn aliases_reject_missing_panels_shared_panels_and_bad_names() {
    for aliases in [
        "{ main = 0 }",
        "{ main = 5 }",
        "{ main = 1, other = 1 }",
        "{ 1st = 1 }",
        "{ \"a b\" = 1 }",
    ] {
        let text = format!("[layouts.work]\ncolumns = [1, 1]\nrows = [1, 1]\naliases = {aliases}");
        assert!(text.parse::<LayoutFile>().is_err(), "{aliases}");
    }
}

#[test]
fn a_layout_needs_columns_and_rows() {
    for body in [
        "columns = [1]",
        "rows = [1]",
        "columns = []\nrows = [1]",
        "columns = [1]\nrows = []",
    ] {
        let text = format!("[layouts.work]\n{body}");
        assert!(text.parse::<LayoutFile>().is_err(), "{body}");
    }
}

#[test]
fn columns_with_panels_of_their_own_are_rejected() {
    let text = "[layouts.work]\ncolumns = [{ weight = 1, panels = [{ weight = 1 }] }]\nrows = [1]";
    assert!(text.parse::<LayoutFile>().is_err());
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
        for text in [
            format!("[layouts.work]\ncolumns=[{weight}]\nrows=[1]"),
            format!("[layouts.work]\ncolumns=[1]\nrows=[{weight}]"),
        ] {
            assert!(text.parse::<LayoutFile>().is_err(), "{text}");
        }
    }
    assert!(
        "[layouts.wide]\ncolumns=[1]\nrows=[1]"
            .parse::<LayoutFile>()
            .is_err()
    );
}

#[test]
fn downward_expansion_cannot_be_turned_off() {
    for value in ["false", "true", "\"left\""] {
        let text = format!("gravity = {value}");
        assert!(text.parse::<LayoutFile>().is_err(), "{text}");
    }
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
