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
/// the given keys.
fn file(top: &str, layout: &str) -> String {
    format!("{top}\n[layouts.l]\n{layout}\n")
}

const ONE: &str = "columns = [1]\nrows = [1]";

const SPEC_EXAMPLE: &str = r#"
gap = { outer = 20, inner = 16 }
stack = { offset = 12, depth = 4 }

[navigation]
focus_cross_display = true
move_cross_display = false

[layouts.work]
columns = [2, 1]
rows = [1, 1]
aliases = { main = 1, side = 2 }
"#;

mod loading {
    use super::*;

    #[test]
    fn the_example_in_the_spec_loads() {
        let config = parse(SPEC_EXAMPLE).unwrap();
        assert_eq!(
            config.gap,
            Gap {
                outer: 20,
                inner: 16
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
        assert_eq!(work.panels.len(), 4);
        assert_eq!(
            work.panels[0],
            Panel {
                x: 0,
                y: 0,
                w: EXTENT / 3 * 2 + 1,
                h: EXTENT / 2,
                alias: Some("main".into()),
            }
        );
    }

    #[test]
    fn a_file_in_the_grid_format_is_rejected_with_a_pointer_to_weights() {
        for (src, key) in [
            (
                "cols = 2\nrows = 1\n[layouts]\nl = [{ x = 0, y = 0, w = 1, h = 1 }]",
                "`cols`",
            ),
            (
                "[layouts]\nl = [{ x = 0, y = 0, w = 1, h = 1 }]",
                "`layouts.l`",
            ),
            ("[displays.d]\nlayouts = [\"wide\"]", "`displays`"),
        ] {
            let message = error(src);
            assert!(
                message.contains(key)
                    && message.contains("grid format")
                    && message.contains("`columns` and `rows` weights"),
                "{message}"
            );
        }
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
    fn unknown_keys_are_rejected_at_every_level() {
        for src in [
            file("colour = 1", ONE),
            file("stack_offset = 12", ONE),
            file("gap = { outer = 1, middle = 2 }", ONE),
            file("stack = { offset = 1, size = 2 }", ONE),
            file("", &format!("{ONE}\nweight = 1")),
        ] {
            assert!(parse(&src).is_err(), "accepted:\n{src}");
        }
    }
}

mod defaults {
    use super::*;

    fn minimal() -> LayoutFile {
        parse(&file("", ONE)).unwrap()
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

    fn with(setting: &str) -> Result<LayoutFile, Error> {
        parse(&file(setting, ONE))
    }

    #[test]
    fn a_single_integer_sets_both_gaps() {
        assert_eq!(with("gap = 6").unwrap().gap, Gap { outer: 6, inner: 6 });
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
}

mod names {
    use super::*;

    #[test]
    fn letters_digits_dashes_and_underscores_are_allowed() {
        let config =
            parse("[layouts.Work-2_b]\ncolumns = [1]\nrows = [1]\naliases = { m-1_X = 1 }")
                .unwrap();
        assert!(config.layouts.contains_key("Work-2_b"));
        assert_eq!(config.layouts["Work-2_b"].panel("m-1_X"), Some(0));
    }

    #[test]
    fn a_layout_name_with_other_characters_is_rejected() {
        let message = error("[layouts.\"my layout\"]\ncolumns = [1]\nrows = [1]");
        assert!(message.contains("layouts"), "{message}");
    }

    #[test]
    fn an_alias_with_other_characters_is_rejected() {
        assert!(parse(&file("", &format!("{ONE}\naliases = {{ \"ä\" = 1 }}"))).is_err());
    }

    #[test]
    fn an_alias_begins_with_a_letter() {
        for alias in ["2", "2nd", "-a", "_a", ""] {
            let src = file("", &format!("{ONE}\naliases = {{ \"{alias}\" = 1 }}"));
            assert!(parse(&src).is_err(), "accepted alias {alias:?}");
        }
    }
}

mod panels {
    use super::*;

    #[test]
    fn panels_are_numbered_from_1_across_the_top_row_first() {
        let config = parse(SPEC_EXAMPLE).unwrap();
        let work = &config.layouts["work"];
        assert_eq!(work.panel("1"), Some(0));
        assert_eq!(work.panel("4"), Some(3));
        assert_eq!(work.panel("0"), None);
        assert_eq!(work.panel("5"), None);
    }

    #[test]
    fn a_panel_is_found_by_its_alias() {
        let config = parse(SPEC_EXAMPLE).unwrap();
        assert_eq!(config.layouts["work"].panel("main"), Some(0));
        assert_eq!(config.layouts["work"].panel("side"), Some(1));
        assert_eq!(config.layouts["work"].panel("other"), None);
    }
}

mod below {
    use super::*;

    /// The panel numbers below panel `number` of a layout with `columns`
    /// and `rows`, nearest first.
    fn below(columns: &str, rows: &str, number: usize) -> Vec<usize> {
        let config = parse(&file("", &format!("columns = {columns}\nrows = {rows}"))).unwrap();
        config.layouts["l"]
            .below(number - 1)
            .into_iter()
            .map(|index| index + 1)
            .collect()
    }

    #[test]
    fn a_panel_has_the_panels_of_its_column_below_it_nearest_first() {
        assert_eq!(below("[1, 1, 1]", "[1, 1, 1]", 2), [5, 8]);
        assert_eq!(below("[1, 1, 1]", "[1, 1, 1]", 4), [7]);
    }

    #[test]
    fn rows_of_different_weights_still_line_up_in_a_column() {
        assert_eq!(below("[2, 1]", "[1, 3, 2]", 2), [4, 6]);
    }

    #[test]
    fn a_panel_in_the_bottom_row_has_none_below_it() {
        assert!(below("[1, 1, 1]", "[1, 1, 1]", 8).is_empty());
        assert!(below("[1]", "[1]", 1).is_empty());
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
