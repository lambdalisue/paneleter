use std::collections::BTreeSet;

use super::*;
use crate::LayoutFile;

const SCREEN: Rect = Rect {
    x: 0,
    y: 0,
    w: 1200,
    h: 900,
};

fn load(src: &str) -> LayoutFile {
    src.parse().expect("the file should load")
}

/// The areas of the occupied panels, keyed by panel number, for a file with
/// one layout `l`.
fn areas(src: &str, screen: Rect, occupied: &[usize]) -> Vec<(usize, Rect)> {
    let config = load(src);
    let occupied: BTreeSet<usize> = occupied.iter().map(|number| number - 1).collect();
    config.layouts["l"]
        .areas(config.grid, config.gap, screen, &occupied)
        .into_iter()
        .map(|(index, area)| (index + 1, area))
        .collect()
}

fn rect(x: i32, y: i32, w: i32, h: i32) -> Rect {
    Rect { x, y, w, h }
}

// One column of three panels, named after the conversation that set the
// rule: C on top, F in the middle, I at the bottom.
const COLUMN: &str = "
cols = 1
rows = 3
[layouts]
l = [
  { x = 0, y = 0, w = 1, h = 1, alias = \"c\" },
  { x = 0, y = 1, w = 1, h = 1, alias = \"f\" },
  { x = 0, y = 2, w = 1, h = 1, alias = \"i\" },
]
";

mod grid {
    use super::*;

    #[test]
    fn a_panel_covers_its_cells() {
        let src = "cols = 4\nrows = 3\n[layouts]\nl = [{ x = 1, y = 1, w = 2, h = 1 }]";
        assert_eq!(areas(src, SCREEN, &[1]), [(1, rect(300, 300, 600, 300))]);
    }

    #[test]
    fn the_screen_origin_moves_every_area() {
        let src = "cols = 4\nrows = 3\n[layouts]\nl = [{ x = 1, y = 1, w = 2, h = 1 }]";
        let screen = rect(-1200, 25, 1200, 900);
        assert_eq!(areas(src, screen, &[1]), [(1, rect(-900, 325, 600, 300))]);
    }

    #[test]
    fn leftover_pixels_are_spread_so_panels_tile_the_screen() {
        let src = "cols = 3\nrows = 1\n[layouts]\nl = [{ x = 0, y = 0, w = 1, h = 1 }, { x = 1, y = 0, w = 1, h = 1 }, { x = 2, y = 0, w = 1, h = 1 }]";
        let screen = rect(0, 0, 100, 10);
        assert_eq!(
            areas(src, screen, &[1, 2, 3]),
            [
                (1, rect(0, 0, 33, 10)),
                (2, rect(33, 0, 34, 10)),
                (3, rect(67, 0, 33, 10)),
            ]
        );
    }

    #[test]
    fn empty_panels_have_no_area() {
        assert_eq!(areas(COLUMN, SCREEN, &[]), []);
    }
}

mod gaps {
    use super::*;

    const TWO_BY_TWO: &str = "
cols = 2
rows = 2
gap = { outer = 10, inner = 20 }
[layouts]
l = [
  { x = 0, y = 0, w = 1, h = 1 },
  { x = 1, y = 0, w = 1, h = 1 },
  { x = 0, y = 1, w = 2, h = 1 },
]
";

    #[test]
    fn the_outer_gap_surrounds_the_grid_and_the_inner_gap_separates_panels() {
        // 1200 - 2 * 10 - 20 leaves 1160 for two columns of 580;
        // 900 - 2 * 10 - 20 leaves 860 for two rows of 430.
        assert_eq!(
            areas(TWO_BY_TWO, SCREEN, &[1, 2, 3]),
            [
                (1, rect(10, 10, 580, 430)),
                (2, rect(610, 10, 580, 430)),
                (3, rect(10, 460, 1180, 430)),
            ]
        );
    }

    #[test]
    fn a_panel_spanning_several_cells_has_no_gap_inside() {
        let (_, area) = areas(TWO_BY_TWO, SCREEN, &[3])[0];
        assert_eq!(area.w, 1180);
    }

    #[test]
    fn the_gap_between_a_panel_and_what_it_borrows_disappears() {
        let src = COLUMN.replace("rows = 3", "rows = 3\ngap = { outer = 0, inner = 30 }");
        // 900 - 2 * 30 leaves 840 for three rows of 280.
        assert_eq!(
            areas(&src, SCREEN, &[1, 3]),
            [(1, rect(0, 0, 1200, 590)), (3, rect(0, 620, 1200, 280))]
        );
    }
}

mod borrowing {
    use super::*;

    #[test]
    fn c_alone_grows_over_f_and_i() {
        assert_eq!(areas(COLUMN, SCREEN, &[1]), [(1, rect(0, 0, 1200, 900))]);
    }

    #[test]
    fn with_c_and_f_occupied_c_keeps_its_own_area_and_f_grows_over_i() {
        assert_eq!(
            areas(COLUMN, SCREEN, &[1, 2]),
            [(1, rect(0, 0, 1200, 300)), (2, rect(0, 300, 1200, 600))]
        );
    }

    #[test]
    fn with_f_empty_and_i_occupied_c_grows_over_f_and_stops_at_i() {
        assert_eq!(
            areas(COLUMN, SCREEN, &[1, 3]),
            [(1, rect(0, 0, 1200, 600)), (3, rect(0, 600, 1200, 300))]
        );
    }

    #[test]
    fn a_panel_does_not_grow_over_a_panel_of_a_different_width() {
        let src = "cols = 2\nrows = 2\n[layouts]\nl = [{ x = 0, y = 0, w = 1, h = 1 }, { x = 0, y = 1, w = 2, h = 1 }]";
        assert_eq!(areas(src, SCREEN, &[1]), [(1, rect(0, 0, 600, 450))]);
    }

    #[test]
    fn empty_panels_covering_the_span_together_are_borrowed_together() {
        let src = "cols = 2\nrows = 2\n[layouts]\nl = [{ x = 0, y = 0, w = 2, h = 1 }, { x = 0, y = 1, w = 1, h = 1 }, { x = 1, y = 1, w = 1, h = 1 }]";
        assert_eq!(areas(src, SCREEN, &[1]), [(1, rect(0, 0, 1200, 900))]);
    }

    #[test]
    fn one_occupied_panel_in_a_step_stops_the_growth() {
        let src = "cols = 2\nrows = 2\n[layouts]\nl = [{ x = 0, y = 0, w = 2, h = 1 }, { x = 0, y = 1, w = 1, h = 1 }, { x = 1, y = 1, w = 1, h = 1 }]";
        assert_eq!(
            areas(src, SCREEN, &[1, 3]),
            [(1, rect(0, 0, 1200, 450)), (3, rect(600, 450, 600, 450))]
        );
    }

    #[test]
    fn a_panel_grows_in_its_own_gravity_direction() {
        let row = |gravity: &str| {
            format!(
                "cols = 3\nrows = 1\ngravity = \"{gravity}\"\n[layouts]\nl = [{{ x = 0, y = 0, w = 1, h = 1 }}, {{ x = 1, y = 0, w = 1, h = 1 }}, {{ x = 2, y = 0, w = 1, h = 1 }}]"
            )
        };
        assert_eq!(
            areas(&row("right"), SCREEN, &[2]),
            [(2, rect(400, 0, 800, 900))]
        );
        assert_eq!(
            areas(&row("left"), SCREEN, &[2]),
            [(2, rect(0, 0, 800, 900))]
        );
        assert_eq!(
            areas(&row("down"), SCREEN, &[2]),
            [(2, rect(400, 0, 400, 900))]
        );
        let up = COLUMN.replace("rows = 3", "rows = 3\ngravity = \"up\"");
        assert_eq!(areas(&up, SCREEN, &[3]), [(3, rect(0, 0, 1200, 900))]);
    }
}

mod cascade {
    use super::*;

    const AREA: Rect = Rect {
        x: 100,
        y: 50,
        w: 600,
        h: 400,
    };

    fn stack(offset: u32, depth: u32) -> Stack {
        Stack { offset, depth }
    }

    #[test]
    fn no_windows_have_no_frames() {
        assert_eq!(stack(12, 4).cascade(AREA, 0), []);
    }

    #[test]
    fn a_single_window_fills_the_area() {
        assert_eq!(stack(12, 4).cascade(AREA, 1), [AREA]);
    }

    #[test]
    fn each_window_is_offset_right_and_down_from_the_one_behind() {
        assert_eq!(
            stack(12, 4).cascade(AREA, 3),
            [
                rect(100, 50, 576, 376),
                rect(112, 62, 576, 376),
                rect(124, 74, 576, 376),
            ]
        );
    }

    #[test]
    fn windows_beyond_the_depth_share_the_last_position() {
        assert_eq!(
            stack(12, 2).cascade(AREA, 4),
            [
                rect(100, 50, 588, 388),
                rect(112, 62, 588, 388),
                rect(112, 62, 588, 388),
                rect(112, 62, 588, 388),
            ]
        );
    }

    #[test]
    fn a_zero_offset_overlaps_the_windows_exactly() {
        assert_eq!(stack(0, 4).cascade(AREA, 2), [AREA, AREA]);
    }
}

mod direction {
    use super::*;

    // A 3x3 grid of 1x1 panels, numbered like a phone keypad:
    //
    //   1 2 3
    //   4 5 6
    //   7 8 9
    fn keypad(gravity: &str) -> String {
        let panels: Vec<String> = (0..9)
            .map(|i| format!("{{ x = {}, y = {}, w = 1, h = 1 }}", i % 3, i / 3))
            .collect();
        format!(
            "cols = 3\nrows = 3\ngravity = \"{gravity}\"\n[layouts]\nl = [\n{}\n]",
            panels.join(",\n")
        )
    }

    fn move_from(src: &str, number: usize, direction: Direction) -> Option<usize> {
        let config = load(src);
        config.layouts["l"]
            .move_target(number - 1, direction)
            .map(|index| index + 1)
    }

    fn focus_from(
        src: &str,
        occupied: &[usize],
        number: usize,
        direction: Direction,
    ) -> Option<usize> {
        let config = load(src);
        let occupied: BTreeSet<usize> = occupied.iter().map(|n| n - 1).collect();
        config.layouts["l"]
            .focus_target(config.grid, &occupied, number - 1, direction)
            .map(|index| index + 1)
    }

    mod moving {
        use super::*;

        #[test]
        fn a_window_moves_to_the_panel_beside_in_each_direction() {
            let src = keypad("down");
            assert_eq!(move_from(&src, 5, Direction::Left), Some(4));
            assert_eq!(move_from(&src, 5, Direction::Right), Some(6));
            assert_eq!(move_from(&src, 5, Direction::Up), Some(2));
            assert_eq!(move_from(&src, 5, Direction::Down), Some(8));
        }

        #[test]
        fn a_window_stays_at_the_edge_of_the_grid() {
            assert_eq!(move_from(&keypad("down"), 6, Direction::Right), None);
            assert_eq!(move_from(&keypad("down"), 2, Direction::Up), None);
        }

        #[test]
        fn the_nearest_panel_beside_wins() {
            let src = "cols = 3\nrows = 1\n[layouts]\nl = [{ x = 0, y = 0, w = 1, h = 1 }, { x = 2, y = 0, w = 1, h = 1 }, { x = 1, y = 0, w = 1, h = 1 }]";
            assert_eq!(move_from(src, 1, Direction::Right), Some(3));
        }

        #[test]
        fn a_window_does_not_move_diagonally() {
            let src = "cols = 2\nrows = 2\n[layouts]\nl = [{ x = 0, y = 1, w = 1, h = 1 }, { x = 1, y = 0, w = 1, h = 1 }]";
            assert_eq!(move_from(src, 1, Direction::Right), None);
            assert_eq!(move_from(src, 1, Direction::Up), None);
        }

        #[test]
        fn empty_and_borrowed_panels_are_destinations() {
            // Panel 2 is empty and borrowed by panel 1 when 1 alone is
            // occupied; moving ignores occupancy altogether.
            assert_eq!(move_from(&keypad("down"), 1, Direction::Down), Some(4));
        }

        #[test]
        fn among_panels_equally_near_the_one_sharing_more_span_wins() {
            let src = "cols = 2\nrows = 3\n[layouts]\nl = [{ x = 0, y = 0, w = 1, h = 3 }, { x = 1, y = 0, w = 1, h = 1 }, { x = 1, y = 1, w = 1, h = 2 }]";
            assert_eq!(move_from(src, 1, Direction::Right), Some(3));
        }

        #[test]
        fn among_panels_sharing_as_much_span_the_upper_or_left_one_wins() {
            let src = "cols = 2\nrows = 2\n[layouts]\nl = [{ x = 0, y = 0, w = 1, h = 2 }, { x = 1, y = 1, w = 1, h = 1 }, { x = 1, y = 0, w = 1, h = 1 }]";
            assert_eq!(move_from(src, 1, Direction::Right), Some(3));
            let src = "cols = 2\nrows = 2\n[layouts]\nl = [{ x = 0, y = 0, w = 2, h = 1 }, { x = 1, y = 1, w = 1, h = 1 }, { x = 0, y = 1, w = 1, h = 1 }]";
            assert_eq!(move_from(src, 1, Direction::Down), Some(3));
        }

        #[test]
        fn overlapping_panels_are_compared_by_their_centres() {
            let src = "cols = 3\nrows = 1\n[layouts]\nl = [{ x = 0, y = 0, w = 2, h = 1 }, { x = 1, y = 0, w = 2, h = 1 }]";
            assert_eq!(move_from(src, 1, Direction::Right), Some(2));
            assert_eq!(move_from(src, 2, Direction::Left), Some(1));
            assert_eq!(move_from(src, 1, Direction::Left), None);
        }
    }

    mod focusing {
        use super::*;

        #[test]
        fn focus_skips_empty_panels() {
            let src = keypad("none");
            assert_eq!(focus_from(&src, &[4, 6], 4, Direction::Right), Some(6));
        }

        #[test]
        fn focus_judges_panels_by_the_area_they_have_grown_to() {
            // Panel 1 grows down over 4 and 7, so it lies beside 9 to the
            // left; panel 5 does not grow and is nearer, but not beside.
            let src = keypad("down").replace(
                "{ x = 1, y = 1, w = 1, h = 1 }",
                "{ x = 1, y = 1, w = 1, h = 1, gravity = \"none\" }",
            );
            assert_eq!(focus_from(&src, &[1, 5, 9], 9, Direction::Left), Some(1));
        }

        #[test]
        fn focus_falls_back_to_the_nearest_window_in_that_direction() {
            let src = keypad("none");
            assert_eq!(focus_from(&src, &[3, 7], 7, Direction::Right), Some(3));
            assert_eq!(focus_from(&src, &[2, 3, 7], 7, Direction::Up), Some(2));
        }

        #[test]
        fn focus_stays_when_no_window_lies_in_that_direction() {
            assert_eq!(
                focus_from(&keypad("none"), &[3, 7], 3, Direction::Right),
                None
            );
        }
    }
}

mod cascade_limits {
    use super::*;

    #[test]
    fn an_offset_beyond_the_range_of_a_coordinate_is_reduced_as_well() {
        let area = rect(0, 0, 600, 400);
        let frames = Stack {
            offset: u32::MAX,
            depth: 4,
        }
        .cascade(area, 2);
        assert!(frames[0].x < frames[1].x, "{frames:?}");
        assert!(frames[1].x + frames[1].w <= area.x + area.w, "{frames:?}");
        assert!(frames[1].w > 0 && frames[1].h > 0, "{frames:?}");
    }

    #[test]
    fn an_offset_too_large_for_the_area_is_reduced_so_every_window_keeps_a_size() {
        let area = rect(0, 0, 600, 400);
        let frames = Stack {
            offset: 300,
            depth: 4,
        }
        .cascade(area, 3);
        for frame in &frames {
            assert!(frame.w > 0 && frame.h > 0, "{frames:?}");
            assert!(frame.x + frame.w <= area.x + area.w, "{frames:?}");
            assert!(frame.y + frame.h <= area.y + area.h, "{frames:?}");
        }
        assert!(
            frames[0].x < frames[1].x && frames[1].x < frames[2].x,
            "{frames:?}"
        );
    }
}

mod gap_limits {
    use super::*;

    fn inside(area: Rect, screen: Rect) -> bool {
        area.w > 0
            && area.h > 0
            && area.x >= screen.x
            && area.y >= screen.y
            && area.x + area.w <= screen.x + screen.w
            && area.y + area.h <= screen.y + screen.h
    }

    #[test]
    fn an_outer_gap_too_large_for_the_screen_still_leaves_the_panel_a_size() {
        let screen = rect(0, 0, 150, 150);
        let src = "cols = 1\nrows = 1\ngap = 100\n[layouts]\nl = [{ x = 0, y = 0, w = 1, h = 1 }]";
        let found = areas(src, screen, &[1]);
        assert!(inside(found[0].1, screen), "{found:?}");
    }

    #[test]
    fn an_inner_gap_too_large_for_the_screen_still_leaves_every_panel_a_size() {
        let screen = rect(0, 0, 300, 300);
        let src = "cols = 3\nrows = 1\ngap = { outer = 0, inner = 400 }\n[layouts]\nl = [\n{ x = 0, y = 0, w = 1, h = 1 },\n{ x = 1, y = 0, w = 1, h = 1 },\n{ x = 2, y = 0, w = 1, h = 1 },\n]";
        let found = areas(src, screen, &[1, 2, 3]);
        for (_, area) in &found {
            assert!(inside(*area, screen), "{found:?}");
        }
        assert!(found[0].1.x + found[0].1.w <= found[1].1.x, "{found:?}");
        assert!(found[1].1.x + found[1].1.w <= found[2].1.x, "{found:?}");
    }
}

mod panel_at_center {
    use super::*;

    const CONFIG: &str = r#"
cols = 4
rows = 2
gap = 10
[layouts]
l = [
  { x = 0, y = 0, w = 1, h = 2 },
  { x = 1, y = 0, w = 2, h = 1 },
  { x = 3, y = 0, w = 1, h = 2 },
  { x = 1, y = 1, w = 2, h = 1 },
]
"#;

    fn at(frame: Rect) -> Option<usize> {
        let file = load(CONFIG);
        file.layouts["l"].panel_at_center(file.grid, file.gap, SCREEN, frame)
    }

    #[test]
    fn uses_the_center_rather_than_the_origin_or_the_nearest_panel_center() {
        assert_eq!(at(rect(100, 50, 600, 100)), Some(1));
        assert_eq!(at(rect(310, 10, 10, 10)), Some(1));
        assert_eq!(at(rect(400, 600, 100, 100)), Some(3));
    }

    #[test]
    fn gaps_and_offscreen_centers_choose_the_nearest_base_panel() {
        assert_eq!(at(rect(-100, 0, 20, 20)), Some(0));
        assert_eq!(at(rect(1500, 600, 100, 100)), Some(2));
        assert_eq!(at(rect(590, 440, 20, 20)), Some(1));
    }

    #[test]
    fn negative_screen_coordinates_work() {
        let file = load(CONFIG);
        assert_eq!(
            file.layouts["l"].panel_at_center(
                file.grid,
                file.gap,
                rect(-1200, -900, 1200, 900),
                rect(-800, -300, 100, 100)
            ),
            Some(3)
        );
    }

    #[test]
    fn zero_or_negative_window_sizes_have_no_center_panel() {
        assert_eq!(at(rect(0, 0, 0, 100)), None);
        assert_eq!(at(rect(0, 0, 100, -1)), None);
    }

    #[test]
    fn extreme_window_coordinates_do_not_overflow() {
        assert_eq!(at(rect(i32::MAX, i32::MAX, i32::MAX, i32::MAX)), Some(2));
        assert_eq!(at(rect(i32::MIN, i32::MIN, 1, 1)), Some(0));
    }
}

#[test]
fn remapping_candidates_maximize_overlap_even_across_different_grids() {
    let new = load(
        "cols = 2\nrows = 2\n[layouts]\nl = [\n{x=0,y=0,w=1,h=1},\n{x=1,y=0,w=1,h=1},\n{x=0,y=1,w=1,h=1},\n{x=1,y=1,w=1,h=1},\n]",
    );
    let old = load("cols = 3\nrows = 2\n[layouts]\nl = [{x=1,y=0,w=1,h=1}]");
    assert_eq!(
        new.layouts["l"].overlap_targets(new.grid, &old.layouts["l"].panels[0], old.grid),
        [0, 1]
    );
}
