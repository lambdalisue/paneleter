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

/// A file with the given top-level settings and one layout `l` with
/// `columns` and `rows`.
fn layout(top: &str, columns: &str, rows: &str) -> String {
    format!("{top}\n[layouts.l]\ncolumns = {columns}\nrows = {rows}\n")
}

/// The areas of the occupied panels, keyed by panel number, for a file with
/// one layout `l`.
fn areas(src: &str, screen: Rect, occupied: &[usize]) -> Vec<(usize, Rect)> {
    let config = load(src);
    let occupied: BTreeSet<usize> = occupied.iter().map(|number| number - 1).collect();
    config.layouts["l"]
        .areas(config.gap, screen, &occupied)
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
gap = 0
[layouts.l]
columns = [1]
rows = [1, 1, 1]
aliases = { c = 1, f = 2, i = 3 }
";

mod weights {
    use super::*;

    #[test]
    fn a_panel_covers_its_share_of_the_screen() {
        let src = layout("gap = 0", "[1, 2, 1]", "[1, 2]");
        assert_eq!(
            areas(&src, SCREEN, &[2, 5]),
            [(2, rect(300, 0, 600, 300)), (5, rect(300, 300, 600, 600))]
        );
    }

    #[test]
    fn the_screen_origin_moves_every_area() {
        let src = layout("gap = 0", "[1, 2, 1]", "[1, 2]");
        let screen = rect(-1200, 25, 1200, 900);
        assert_eq!(
            areas(&src, screen, &[2, 5]),
            [
                (2, rect(-900, 25, 600, 300)),
                (5, rect(-900, 325, 600, 600))
            ]
        );
    }

    #[test]
    fn leftover_pixels_are_spread_so_panels_tile_the_screen() {
        let src = layout("gap = 0", "[1, 1, 1]", "[1]");
        let screen = rect(0, 0, 100, 10);
        assert_eq!(
            areas(&src, screen, &[1, 2, 3]),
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

    #[test]
    fn the_outer_gap_surrounds_the_panels_and_the_inner_gap_separates_them() {
        // 1200 - 2 * 10 - 20 leaves 1160 for two columns of 580;
        // 900 - 2 * 10 - 20 leaves 860 for two rows of 430.
        let src = layout("gap = { outer = 10, inner = 20 }", "[1, 1]", "[1, 1]");
        assert_eq!(
            areas(&src, SCREEN, &[1, 2, 3, 4]),
            [
                (1, rect(10, 10, 580, 430)),
                (2, rect(610, 10, 580, 430)),
                (3, rect(10, 460, 580, 430)),
                (4, rect(610, 460, 580, 430)),
            ]
        );
    }

    #[test]
    fn the_gap_between_a_panel_and_what_it_borrows_disappears() {
        let src = COLUMN.replace("gap = 0", "gap = { outer = 0, inner = 30 }");
        // 900 - 2 * 30 leaves 840 for three rows of 280.
        assert_eq!(
            areas(&src, SCREEN, &[1, 3]),
            [(1, rect(0, 0, 1200, 590)), (3, rect(0, 620, 1200, 280))]
        );
    }

    #[test]
    fn gaps_that_leave_no_room_give_no_area_rather_than_a_nonpositive_one() {
        let src = layout("gap = 100", "[1]", "[1]");
        assert_eq!(areas(&src, rect(0, 0, 150, 150), &[1]), []);
        let src = layout("gap = { outer = 0, inner = 400 }", "[1, 1, 1]", "[1]");
        assert_eq!(areas(&src, rect(0, 0, 300, 300), &[1, 2, 3]), []);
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
    fn a_panel_grows_only_within_its_own_column() {
        let src = layout("gap = 0", "[1, 1]", "[1, 1]");
        assert_eq!(
            areas(&src, SCREEN, &[1, 4]),
            [(1, rect(0, 0, 600, 900)), (4, rect(600, 450, 600, 450))]
        );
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

    // Three columns of three rows, numbered like a phone keypad:
    //
    //   1 2 3
    //   4 5 6
    //   7 8 9
    fn keypad() -> String {
        layout("", "[1, 1, 1]", "[1, 1, 1]")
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
            .focus_target(&occupied, number - 1, direction)
            .map(|index| index + 1)
    }

    mod moving {
        use super::*;

        #[test]
        fn a_window_moves_to_the_panel_beside_in_each_direction() {
            let src = keypad();
            assert_eq!(move_from(&src, 5, Direction::Left), Some(4));
            assert_eq!(move_from(&src, 5, Direction::Right), Some(6));
            assert_eq!(move_from(&src, 5, Direction::Up), Some(2));
            assert_eq!(move_from(&src, 5, Direction::Down), Some(8));
        }

        #[test]
        fn a_window_stays_at_the_edge_of_the_screen() {
            assert_eq!(move_from(&keypad(), 6, Direction::Right), None);
            assert_eq!(move_from(&keypad(), 2, Direction::Up), None);
        }

        #[test]
        fn the_nearest_panel_beside_wins() {
            let src = layout("", "[1, 1, 1]", "[1]");
            assert_eq!(move_from(&src, 1, Direction::Right), Some(2));
        }

        #[test]
        fn empty_and_borrowed_panels_are_destinations() {
            // Panel 4 is empty and borrowed by panel 1 when 1 alone is
            // occupied; moving ignores occupancy altogether.
            assert_eq!(move_from(&keypad(), 1, Direction::Down), Some(4));
        }
    }

    mod focusing {
        use super::*;

        #[test]
        fn focus_skips_empty_panels() {
            assert_eq!(focus_from(&keypad(), &[4, 6], 4, Direction::Right), Some(6));
        }

        #[test]
        fn focus_judges_panels_by_the_area_they_have_grown_to() {
            // Panel 1 grows down over 4 and 7, so it lies beside 6 to the
            // left; panel 8 is nearer, but not beside.
            assert_eq!(
                focus_from(&keypad(), &[1, 6, 8, 9], 6, Direction::Left),
                Some(1)
            );
        }

        #[test]
        fn focus_falls_back_to_the_nearest_window_in_that_direction() {
            assert_eq!(
                focus_from(&keypad(), &[1, 4, 8, 9], 1, Direction::Right),
                Some(8)
            );
            assert_eq!(
                focus_from(&keypad(), &[2, 3, 5, 6, 7], 7, Direction::Up),
                Some(2)
            );
        }

        #[test]
        fn focus_stays_when_no_window_lies_in_that_direction() {
            assert_eq!(focus_from(&keypad(), &[3, 7], 3, Direction::Right), None);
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

mod panel_at_center {
    use super::*;

    // With a gap of 10 the columns span x 10..300, 310..890 and 900..1190,
    // and the rows y 10..445 and 455..890.
    fn config() -> String {
        layout("gap = 10", "[1, 2, 1]", "[1, 1]")
    }

    fn at(frame: Rect) -> Option<usize> {
        let file = load(&config());
        file.layouts["l"].panel_at_center(file.gap, SCREEN, frame)
    }

    #[test]
    fn uses_the_center_rather_than_the_origin_or_the_nearest_panel_center() {
        assert_eq!(at(rect(100, 50, 600, 100)), Some(1));
        assert_eq!(at(rect(310, 10, 10, 10)), Some(1));
        assert_eq!(at(rect(400, 600, 100, 100)), Some(4));
    }

    #[test]
    fn gaps_and_offscreen_centers_choose_the_nearest_base_panel() {
        assert_eq!(at(rect(-100, 0, 20, 20)), Some(0));
        assert_eq!(at(rect(1500, 600, 100, 100)), Some(5));
        assert_eq!(at(rect(590, 440, 20, 20)), Some(1));
    }

    #[test]
    fn negative_screen_coordinates_work() {
        let file = load(&config());
        assert_eq!(
            file.layouts["l"].panel_at_center(
                file.gap,
                rect(-1200, -900, 1200, 900),
                rect(-800, -300, 100, 100)
            ),
            Some(4)
        );
    }

    #[test]
    fn zero_or_negative_window_sizes_have_no_center_panel() {
        assert_eq!(at(rect(0, 0, 0, 100)), None);
        assert_eq!(at(rect(0, 0, 100, -1)), None);
    }

    #[test]
    fn extreme_window_coordinates_do_not_overflow() {
        assert_eq!(at(rect(i32::MAX, i32::MAX, i32::MAX, i32::MAX)), Some(5));
        assert_eq!(at(rect(i32::MIN, i32::MIN, 1, 1)), Some(0));
    }
}

#[test]
fn remapping_candidates_maximize_overlap_even_across_different_divisions() {
    let new = load(&layout("", "[1, 1]", "[1, 1]"));
    let old = load(&layout("", "[1, 1, 1]", "[1, 1]"));
    assert_eq!(
        new.layouts["l"].overlap_targets(&old.layouts["l"].panels[1]),
        [0, 1]
    );
}
