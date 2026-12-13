use super::*;

fn parse(src: &str) -> Result<LayoutFile, Error> {
    src.parse()
}

fn error(src: &str) -> String {
    parse(src)
        .expect_err("the file should be rejected")
        .to_string()
}

/// A file with the given top-level settings and one layout `l` holding
/// `panels`, written as inline tables separated by commas.
fn file(top: &str, panels: &str) -> String {
    format!("{top}\n[layouts]\nl = [\n{panels}\n]\n")
}

/// A file on a `cols` x `rows` grid with one layout `l` holding `panels`.
fn grid(cols: u32, rows: u32, panels: &str) -> String {
    file(&format!("cols = {cols}\nrows = {rows}"), panels)
}

const ONE: &str = "{ x = 0, y = 0, w = 1, h = 1 }";

/// The panel numbers `number` grows over, step by step.
fn steps(cols: u32, rows: u32, panels: &str, number: usize) -> Vec<Vec<usize>> {
    let config = parse(&grid(cols, rows, panels)).expect("the file should load");
    config.layouts["l"]
        .borrow_steps(config.grid, number - 1)
        .into_iter()
        .map(|step| step.into_iter().map(|index| index + 1).collect())
        .collect()
}

const SPEC_EXAMPLE: &str = r#"
cols = 3
rows = 2
gap = { outer = 12, inner = 8 }
stack = { offset = 12, depth = 4 }

[displays.external]
match = "DELL U2723QE"
layouts = ["work", "focus"]

[displays.other]
layouts = ["focus"]

[layouts]
work = [
  { x = 0, y = 0, w = 2, h = 2, alias = "main" },  # panel 1
  { x = 2, y = 0, w = 1, h = 1 },                  # panel 2
  { x = 2, y = 1, w = 1, h = 1 },                  # panel 3
]
focus = [
  { x = 0, y = 0, w = 3, h = 2, alias = "main" },  # panel 1
]
"#;

/// The spec example with its `displays` replaced.
fn with_displays(displays: &str) -> String {
    let start = SPEC_EXAMPLE.find("[displays.external]").unwrap();
    let end = SPEC_EXAMPLE.find("[layouts]").unwrap();
    format!(
        "{}{displays}\n{}",
        &SPEC_EXAMPLE[..start],
        &SPEC_EXAMPLE[end..]
    )
}

mod loading {
    use super::*;

    #[test]
    fn the_example_in_the_spec_loads() {
        let config = parse(SPEC_EXAMPLE).unwrap();
        assert_eq!(config.grid, Grid { cols: 3, rows: 2 });
        assert_eq!(
            config.gap,
            Gap {
                outer: 12,
                inner: 8
            }
        );
        assert_eq!(
            config.stack,
            Stack {
                offset: 12,
                depth: 4
            }
        );
        let work = &config.layouts["work"];
        assert_eq!(work.panels.len(), 3);
        assert_eq!(
            work.panels[0],
            Panel {
                x: 0,
                y: 0,
                w: 2,
                h: 2,
                alias: Some("main".into()),
                gravity: Gravity::Down
            }
        );
        assert_eq!(config.layouts["focus"].panels.len(), 1);
    }

    #[test]
    fn a_file_that_is_not_toml_is_rejected() {
        assert!(parse("layouts = [").is_err());
    }

    #[test]
    fn empty_custom_layouts_use_the_standard_catalog() {
        assert_eq!(parse("layouts = {}").unwrap().layouts.len(), 6);
        assert_eq!(parse("").unwrap().layouts.len(), 6);
    }

    #[test]
    fn a_layout_holds_at_least_one_panel() {
        let message = error(&grid(1, 1, ""));
        assert!(message.contains("layouts.l"), "{message}");
    }

    #[test]
    fn unknown_keys_are_rejected_at_every_level() {
        for src in [
            file("colour = 1", ONE),
            file("stack_offset = 12", ONE),
            file("gap = { outer = 1, middle = 2 }", ONE),
            file("stack = { offset = 1, size = 2 }", ONE),
            file("", "{ x = 0, y = 0, w = 1, h = 1, z = 0 }"),
            format!(
                "[displays.d]\nlayouts = [\"l\"]\nname = \"x\"\n{}",
                file("", ONE)
            ),
        ] {
            assert!(parse(&src).is_err(), "accepted:\n{src}");
        }
    }

    #[test]
    fn negative_numbers_are_rejected() {
        assert!(parse(&file("", "{ x = -1, y = 0, w = 1, h = 1 }")).is_err());
    }
}

mod defaults {
    use super::*;

    fn minimal() -> LayoutFile {
        parse(&file("", ONE)).unwrap()
    }

    #[test]
    fn the_grid_is_16_columns_by_8_rows() {
        assert_eq!(minimal().grid, Grid { cols: 16, rows: 8 });
    }

    #[test]
    fn gravity_is_down() {
        assert_eq!(minimal().gravity, Gravity::Down);
        assert_eq!(minimal().layouts["l"].panels[0].gravity, Gravity::Down);
    }

    #[test]
    fn gaps_are_zero() {
        assert_eq!(minimal().gap, Gap { outer: 0, inner: 0 });
    }

    #[test]
    fn stack_offset_is_12_and_depth_is_4() {
        assert_eq!(
            minimal().stack,
            Stack {
                offset: 12,
                depth: 4
            }
        );
    }

    #[test]
    fn a_panel_has_no_alias() {
        assert_eq!(minimal().layouts["l"].panels[0].alias, None);
    }
}

mod settings {
    use super::*;

    const TWO: &str =
        "{ x = 0, y = 0, w = 1, h = 1 },\n{ x = 1, y = 0, w = 1, h = 1, gravity = \"left\" }";

    fn with(setting: &str) -> Result<LayoutFile, Error> {
        parse(&file(&format!("cols = 2\nrows = 1\n{setting}"), TWO))
    }

    #[test]
    fn a_panel_takes_the_top_level_gravity_unless_it_sets_its_own() {
        let config = with("gravity = \"right\"").unwrap();
        let panels = &config.layouts["l"].panels;
        assert_eq!(panels[0].gravity, Gravity::Right);
        assert_eq!(panels[1].gravity, Gravity::Left);
    }

    #[test]
    fn every_direction_and_none_are_gravities() {
        for (word, gravity) in [
            ("down", Gravity::Down),
            ("up", Gravity::Up),
            ("left", Gravity::Left),
            ("right", Gravity::Right),
            ("none", Gravity::None),
        ] {
            let config = with(&format!("gravity = \"{word}\"")).unwrap();
            assert_eq!(config.gravity, gravity);
        }
        assert!(with("gravity = \"sideways\"").is_err());
    }

    #[test]
    fn a_single_integer_sets_both_gaps() {
        assert_eq!(with("gap = 6").unwrap().gap, Gap { outer: 6, inner: 6 });
    }

    #[test]
    fn a_gap_left_out_of_the_table_is_zero() {
        assert_eq!(
            with("gap = { inner = 4 }").unwrap().gap,
            Gap { outer: 0, inner: 4 }
        );
    }

    #[test]
    fn a_stack_key_left_out_keeps_its_default() {
        assert_eq!(
            with("stack = { offset = 20 }").unwrap().stack,
            Stack {
                offset: 20,
                depth: 4
            }
        );
    }

    #[test]
    fn stack_depth_is_at_least_one() {
        assert!(error(&file("stack = { depth = 0 }", ONE)).contains("stack.depth"));
        assert!(with("stack = { depth = 1 }").is_ok());
    }

    #[test]
    fn the_grid_applies_to_every_layout() {
        let src = "cols = 2\nrows = 1\n[displays.d]\nlayouts = [\"a\", \"b\"]\n[layouts]\na = [{ x = 0, y = 0, w = 2, h = 1 }]\nb = [{ x = 0, y = 0, w = 3, h = 1 }]";
        let message = error(src);
        assert!(message.contains("layouts.b"), "{message}");
    }
}

mod displays {
    use super::*;

    #[test]
    fn a_display_uses_the_entry_matching_its_name() {
        let config = parse(SPEC_EXAMPLE).unwrap();
        assert_eq!(
            config.display("DELL U2723QE").unwrap().layouts,
            ["work", "focus"]
        );
    }

    #[test]
    fn names_are_compared_exactly() {
        let config = parse(SPEC_EXAMPLE).unwrap();
        assert_eq!(config.display("dell u2723qe").unwrap().layouts, ["focus"]);
        assert_eq!(config.display("DELL U2723QE ").unwrap().layouts, ["focus"]);
    }

    #[test]
    fn a_display_no_entry_matches_uses_the_entry_without_match() {
        let config = parse(SPEC_EXAMPLE).unwrap();
        assert_eq!(
            config.display("Built-in Retina Display").unwrap().layouts,
            ["focus"]
        );
    }

    #[test]
    fn a_display_is_left_alone_without_a_matching_or_default_entry() {
        let config = parse(&with_displays(
            "[displays.external]\nmatch = \"DELL U2723QE\"\nlayouts = [\"work\"]",
        ))
        .unwrap();
        assert!(config.display("Built-in Retina Display").is_none());
    }

    #[test]
    fn a_single_layout_applies_to_every_display_without_displays() {
        let config = parse(&file("", ONE)).unwrap();
        assert_eq!(config.display("anything").unwrap().layouts, ["l"]);
    }

    #[test]
    fn several_layouts_need_displays() {
        let message = error(&with_displays(""));
        assert!(message.contains("displays"), "{message}");
    }

    #[test]
    fn an_entry_lists_at_least_one_layout() {
        let message = error(&with_displays("[displays.d]\nlayouts = []"));
        assert!(message.contains("displays.d.layouts"), "{message}");
    }

    #[test]
    fn an_entry_lists_only_defined_layouts() {
        let message = error(&with_displays(
            "[displays.d]\nlayouts = [\"work\", \"play\"]",
        ));
        assert!(message.contains("play"), "{message}");
    }

    #[test]
    fn an_entry_lists_a_layout_once() {
        let message = error(&with_displays(
            "[displays.d]\nlayouts = [\"work\", \"work\"]",
        ));
        assert!(message.contains("displays.d.layouts"), "{message}");
    }

    #[test]
    fn a_layout_may_be_listed_for_several_displays_or_none() {
        assert!(
            parse(&with_displays(
                "[displays.a]\nmatch = \"A\"\nlayouts = [\"focus\"]\n[displays.b]\nlayouts = [\"focus\"]"
            ))
            .is_ok()
        );
    }

    #[test]
    fn two_entries_do_not_share_a_match() {
        let message = error(&with_displays(
            "[displays.a]\nmatch = \"A\"\nlayouts = [\"work\"]\n[displays.b]\nmatch = \"A\"\nlayouts = [\"focus\"]",
        ));
        assert!(
            message.contains("displays.a") && message.contains("displays.b"),
            "{message}"
        );
    }

    #[test]
    fn at_most_one_entry_leaves_match_out() {
        let message = error(&with_displays(
            "[displays.a]\nlayouts = [\"work\"]\n[displays.b]\nlayouts = [\"focus\"]",
        ));
        assert!(
            message.contains("displays.a") && message.contains("displays.b"),
            "{message}"
        );
    }
}

mod names {
    use super::*;

    #[test]
    fn letters_digits_dashes_and_underscores_are_allowed() {
        let config =
            parse("[layouts]\nWork-2_b = [{ x = 0, y = 0, w = 1, h = 1, alias = \"m-1_X\" }]")
                .unwrap();
        assert!(config.layouts.contains_key("Work-2_b"));
    }

    #[test]
    fn a_layout_name_with_other_characters_is_rejected() {
        let message = error("[layouts]\n\"my layout\" = [{ x = 0, y = 0, w = 1, h = 1 }]");
        assert!(message.contains("my layout"), "{message}");
    }

    #[test]
    fn a_display_entry_name_with_other_characters_is_rejected() {
        let message = error(&with_displays(
            "[displays.\"my display\"]\nlayouts = [\"work\"]",
        ));
        assert!(message.contains("my display"), "{message}");
    }

    #[test]
    fn an_alias_with_other_characters_is_rejected() {
        let message = error(&file("", "{ x = 0, y = 0, w = 1, h = 1, alias = \"ä\" }"));
        assert!(message.contains("ä"), "{message}");
    }

    #[test]
    fn an_alias_begins_with_a_letter() {
        for alias in ["2", "2nd", "-a", "_a", ""] {
            let src = file(
                "",
                &format!("{{ x = 0, y = 0, w = 1, h = 1, alias = \"{alias}\" }}"),
            );
            assert!(parse(&src).is_err(), "accepted alias {alias:?}");
        }
    }
}

mod panels {
    use super::*;

    #[test]
    fn panels_are_numbered_from_1_in_the_order_written() {
        let config = parse(SPEC_EXAMPLE).unwrap();
        let work = &config.layouts["work"];
        assert_eq!(work.panel("1"), Some(0));
        assert_eq!(work.panel("3"), Some(2));
        assert_eq!(work.panel("0"), None);
        assert_eq!(work.panel("4"), None);
    }

    #[test]
    fn a_panel_is_found_by_its_alias() {
        let config = parse(SPEC_EXAMPLE).unwrap();
        assert_eq!(config.layouts["work"].panel("main"), Some(0));
        assert_eq!(config.layouts["focus"].panel("main"), Some(0));
        assert_eq!(config.layouts["work"].panel("side"), None);
    }

    #[test]
    fn two_panels_of_a_layout_do_not_share_an_alias() {
        let message = error(&grid(
            2,
            1,
            "{ x = 0, y = 0, w = 1, h = 1, alias = \"a\" },\n{ x = 1, y = 0, w = 1, h = 1, alias = \"a\" }",
        ));
        assert!(
            message.contains("panel 1") && message.contains("panel 2"),
            "{message}"
        );
    }

    #[test]
    fn panel_width_and_height_are_at_least_one() {
        assert!(error(&grid(2, 2, "{ x = 0, y = 0, w = 0, h = 1 }")).contains("panel 1"));
        assert!(error(&grid(2, 2, "{ x = 0, y = 0, w = 1, h = 0 }")).contains("panel 1"));
    }

    #[test]
    fn cols_and_rows_are_at_least_one() {
        assert!(error(&grid(0, 1, ONE)).contains("`cols`"));
        assert!(error(&grid(1, 0, ONE)).contains("`rows`"));
    }

    #[test]
    fn a_panel_lies_inside_the_grid() {
        assert!(parse(&grid(3, 2, "{ x = 1, y = 1, w = 2, h = 1 }")).is_ok());
        for panel in [
            "{ x = 2, y = 0, w = 2, h = 1 }",
            "{ x = 0, y = 1, w = 1, h = 2 }",
            "{ x = 3, y = 0, w = 1, h = 1 }",
            "{ x = 4294967295, y = 0, w = 1, h = 1 }",
        ] {
            let message = error(&grid(3, 2, &format!("{ONE},\n{panel}")));
            assert!(message.contains("panel 2"), "{message}");
        }
    }

    #[test]
    fn overlapping_panels_load_with_a_warning() {
        let config = parse(&grid(
            3,
            3,
            "{ x = 0, y = 0, w = 2, h = 2 },\n{ x = 1, y = 1, w = 2, h = 2 }",
        ))
        .unwrap();
        assert_eq!(config.layouts["l"].panels.len(), 2);
        let [warning] = config.warnings.as_slice() else {
            panic!("expected one warning: {:?}", config.warnings);
        };
        let message = warning.to_string();
        assert!(
            message.contains("layouts.l")
                && message.contains("panel 1")
                && message.contains("panel 2"),
            "{message}"
        );
    }

    #[test]
    fn panels_that_only_touch_load_without_warnings() {
        let panels = "{ x = 0, y = 0, w = 1, h = 1 },\n{ x = 1, y = 0, w = 1, h = 1 }";
        assert!(parse(&grid(2, 1, panels)).unwrap().warnings.is_empty());
    }

    #[test]
    fn the_spec_example_loads_without_warnings() {
        assert!(parse(SPEC_EXAMPLE).unwrap().warnings.is_empty());
    }

    #[test]
    fn cells_no_panel_covers_are_allowed() {
        assert!(parse(&grid(3, 3, "{ x = 1, y = 1, w = 1, h = 1 }")).is_ok());
    }
}

mod borrow_steps {
    use super::*;

    // A 3x3 grid of 1x1 panels, numbered like a phone keypad:
    //
    //   1 2 3
    //   4 5 6
    //   7 8 9
    fn keypad(gravity: &str) -> String {
        (0..9)
            .map(|i| {
                format!(
                    "{{ x = {}, y = {}, w = 1, h = 1, gravity = \"{gravity}\" }}",
                    i % 3,
                    i / 3
                )
            })
            .collect::<Vec<_>>()
            .join(",\n")
    }

    #[test]
    fn each_direction_steps_panel_by_panel_to_the_edge() {
        assert_eq!(steps(3, 3, &keypad("down"), 2), [[5], [8]]);
        assert_eq!(steps(3, 3, &keypad("up"), 8), [[5], [2]]);
        assert_eq!(steps(3, 3, &keypad("right"), 4), [[5], [6]]);
        assert_eq!(steps(3, 3, &keypad("left"), 6), [[5], [4]]);
    }

    #[test]
    fn a_panel_on_the_edge_of_its_gravity_has_no_steps() {
        assert!(steps(3, 3, &keypad("down"), 8).is_empty());
    }

    #[test]
    fn gravity_none_has_no_steps() {
        assert!(steps(3, 3, &keypad("none"), 2).is_empty());
    }

    #[test]
    fn a_panel_of_a_different_width_stops_the_steps() {
        let panels = "{ x = 0, y = 0, w = 1, h = 1 },\n{ x = 0, y = 1, w = 2, h = 1 }";
        assert!(steps(2, 2, panels, 1).is_empty());
    }

    #[test]
    fn panels_that_together_cover_the_span_are_one_step() {
        let panels = "
            { x = 0, y = 0, w = 2, h = 1 },
            { x = 1, y = 1, w = 1, h = 1 },
            { x = 0, y = 1, w = 1, h = 1 },
            { x = 0, y = 2, w = 2, h = 1 },
        ";
        assert_eq!(steps(2, 3, panels, 1), [vec![3, 2], vec![4]]);
    }

    #[test]
    fn panels_covering_the_span_in_different_heights_stop_the_steps() {
        let panels = "
            { x = 0, y = 0, w = 2, h = 1 },
            { x = 0, y = 1, w = 1, h = 1 },
            { x = 1, y = 1, w = 1, h = 2 },
        ";
        assert!(steps(2, 3, panels, 1).is_empty());
    }

    #[test]
    fn a_panel_sticking_out_of_the_span_stops_the_steps() {
        let panels = "
            { x = 0, y = 0, w = 2, h = 1 },
            { x = 0, y = 1, w = 1, h = 1 },
            { x = 1, y = 1, w = 2, h = 1 },
        ";
        assert!(steps(3, 2, panels, 1).is_empty());
    }

    #[test]
    fn a_cell_no_panel_covers_stops_the_steps() {
        let half = "{ x = 0, y = 0, w = 2, h = 1 },\n{ x = 0, y = 1, w = 1, h = 1 }";
        assert!(steps(2, 2, half, 1).is_empty());
        let gap_row = "{ x = 0, y = 0, w = 1, h = 1 },\n{ x = 0, y = 2, w = 1, h = 1 }";
        assert!(steps(1, 3, gap_row, 1).is_empty());
    }

    #[test]
    fn a_taller_panel_of_the_same_span_is_one_step() {
        let panels = "{ x = 0, y = 0, w = 1, h = 1 },\n{ x = 0, y = 1, w = 1, h = 3 }";
        assert_eq!(steps(1, 4, panels, 1), [[2]]);
    }
}

mod rivals {
    use super::*;

    fn column(gravities: [&str; 3]) -> String {
        gravities
            .iter()
            .enumerate()
            .map(|(y, g)| format!("{{ x = 0, y = {y}, w = 1, h = 1, gravity = \"{g}\" }}"))
            .collect::<Vec<_>>()
            .join(",\n")
    }

    #[test]
    fn two_panels_facing_one_empty_panel_are_rejected() {
        let message = error(&grid(1, 3, &column(["down", "down", "up"])));
        for name in ["panel 1", "panel 2", "panel 3"] {
            assert!(message.contains(name), "{message}");
        }
    }

    #[test]
    fn panels_reaching_one_empty_panel_from_different_sides_are_rejected() {
        let panels = "
            { x = 1, y = 0, w = 1, h = 1 },
            { x = 1, y = 1, w = 1, h = 1 },
            { x = 0, y = 1, w = 1, h = 1, gravity = \"right\" },
        ";
        assert!(parse(&grid(2, 2, panels)).is_err());
    }

    #[test]
    fn a_panel_behind_another_of_the_same_gravity_is_no_rival() {
        // Panel 1 reaches panel 3 only while panel 2 is empty, and then
        // panel 2 borrows nothing.
        assert!(parse(&grid(1, 3, &column(["down", "down", "down"]))).is_ok());
    }

    #[test]
    fn two_panels_growing_into_each_other_are_no_rivals() {
        let panels =
            "{ x = 0, y = 0, w = 1, h = 1 },\n{ x = 0, y = 1, w = 1, h = 1, gravity = \"up\" }";
        assert!(parse(&grid(1, 2, panels)).is_ok());
    }

    #[test]
    fn a_panel_reaching_past_its_rival_is_no_rival() {
        // Panel 1 reaches panel 3 only through panel 2, which must then be
        // empty and so cannot borrow.
        assert!(parse(&grid(2, 3, &column(["down", "right", "down"]))).is_ok());
    }

    #[test]
    fn a_panel_with_gravity_none_is_no_rival() {
        assert!(parse(&grid(1, 3, &column(["down", "down", "none"]))).is_ok());
    }

    #[test]
    fn the_spec_example_has_no_rivals() {
        assert!(parse(SPEC_EXAMPLE).is_ok());
    }
}

mod span_cover {
    use super::*;

    #[test]
    fn overlapping_panels_that_together_match_the_span_width_do_not_cover_it() {
        let panels = "
            { x = 0, y = 0, w = 2, h = 1 },
            { x = 0, y = 1, w = 1, h = 1 },
            { x = 0, y = 1, w = 1, h = 1 },
        ";
        assert!(steps(2, 2, panels, 1).is_empty());
    }
}

mod navigation {
    use super::*;

    #[test]
    fn focus_crosses_displays_by_default_but_window_moves_do_not() {
        let file = parse(&file("", ONE)).unwrap();
        assert!(file.navigation.focus_cross_display);
        assert!(!file.navigation.move_cross_display);
    }

    #[test]
    fn crossing_can_be_set_independently_and_partial_tables_keep_defaults() {
        let config = parse(&file(
            "navigation = { focus_cross_display = false, move_cross_display = true }",
            ONE,
        ))
        .unwrap();
        assert!(!config.navigation.focus_cross_display);
        assert!(config.navigation.move_cross_display);
        let config = parse(&file("navigation = { move_cross_display = true }", ONE)).unwrap();
        assert!(config.navigation.focus_cross_display);
        assert!(config.navigation.move_cross_display);
    }

    #[test]
    fn unknown_navigation_options_and_non_booleans_are_rejected() {
        for top in [
            "navigation = { focus_cross_disply = true }",
            "navigation = { move_cross_display = 1 }",
        ] {
            assert!(parse(&file(top, ONE)).is_err());
        }
    }
}
