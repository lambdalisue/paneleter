use std::collections::BTreeSet;

use super::*;
use crate::Config;

const SCREEN: Rect = Rect {
    x: 0,
    y: 0,
    w: 1200,
    h: 900,
};

fn load(src: &str) -> Config {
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
