use std::collections::{BTreeMap, BTreeSet};

use crate::{Gap, Grid, Layout, Panel, Stack};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Left,
    Right,
    Up,
    Down,
}

/// A rectangle in logical pixels, its origin at the top left and `y`
/// growing downward.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

/// A rectangle of grid cells.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Cells {
    x: u32,
    y: u32,
    w: u32,
    h: u32,
}

impl Cells {
    fn of(panel: &Panel) -> Self {
        Cells {
            x: panel.x,
            y: panel.y,
            w: panel.w,
            h: panel.h,
        }
    }

    fn union(self, other: Cells) -> Self {
        let x = self.x.min(other.x);
        let y = self.y.min(other.y);
        Cells {
            x,
            y,
            w: (self.x + self.w).max(other.x + other.w) - x,
            h: (self.y + self.h).max(other.y + other.h) - y,
        }
    }
}

impl Layout {
    /// The area on `screen` of each occupied panel, keyed by panel index:
    /// its own cells grown by gravity over the empty panels it borrows.
    pub fn areas(
        &self,
        grid: Grid,
        gap: Gap,
        screen: Rect,
        occupied: &BTreeSet<usize>,
    ) -> BTreeMap<usize, Rect> {
        self.grown_cells(grid, occupied)
            .into_iter()
            .map(|(index, cells)| (index, to_pixels(cells, grid, gap, screen)))
            .collect()
    }

    /// The cells each occupied panel covers once grown by gravity.
    fn grown_cells(&self, grid: Grid, occupied: &BTreeSet<usize>) -> BTreeMap<usize, Cells> {
        occupied
            .iter()
            .filter(|&&index| index < self.panels.len())
            .map(|&index| {
                let mut cells = Cells::of(&self.panels[index]);
                for step in self.borrow_steps(grid, index) {
                    if step.iter().any(|i| occupied.contains(i)) {
                        break;
                    }
                    for i in step {
                        cells = cells.union(Cells::of(&self.panels[i]));
                    }
                }
                (index, cells)
            })
            .collect()
    }
}

fn to_pixels(cells: Cells, grid: Grid, gap: Gap, screen: Rect) -> Rect {
    let across = Axis {
        start: screen.x,
        length: screen.w,
        count: grid.cols,
        gap,
    };
    let down = Axis {
        start: screen.y,
        length: screen.h,
        count: grid.rows,
        gap,
    };
    let (x, w) = across.span(cells.x, cells.w);
    let (y, h) = down.span(cells.y, cells.h);
    Rect { x, y, w, h }
}

/// One direction of the grid on the screen.
struct Axis {
    start: i32,
    length: i32,
    count: u32,
    gap: Gap,
}

impl Axis {
    /// Where cell line `line` falls, counting the inner gap after each cell
    /// as part of it. Lines are rounded one by one, so leftover pixels are
    /// spread over the cells and adjacent panels share their edges.
    fn line(&self, line: u32) -> i32 {
        let outer = f64::from(self.gap.outer);
        let inner = f64::from(self.gap.inner);
        let pitch = (f64::from(self.length) - 2.0 * outer + inner) / f64::from(self.count);
        self.start + (outer + f64::from(line) * pitch).round() as i32
    }

    fn span(&self, first: u32, cells: u32) -> (i32, i32) {
        let start = self.line(first);
        let end = self.line(first + cells) - self.gap.inner as i32;
        (start, end - start)
    }
}

impl Layout {
    /// The panel a window in panel `from` moves to: the nearest panel lying
    /// beside it in `direction`, empty or not.
    pub fn move_target(&self, grid: Grid, from: usize, direction: Direction) -> Option<usize> {
        let cells: BTreeMap<usize, Cells> = self
            .panels
            .iter()
            .enumerate()
            .map(|(i, panel)| (i, Cells::of(panel)))
            .collect();
        nearest(&cells, from, direction, grid, false)
    }

    /// The occupied panel focus moves to from panel `from`, judging each
    /// occupied panel by the area it has grown to: the nearest beside it in
    /// `direction`, or else the nearest anywhere in that direction.
    pub fn focus_target(
        &self,
        grid: Grid,
        occupied: &BTreeSet<usize>,
        from: usize,
        direction: Direction,
    ) -> Option<usize> {
        let mut cells = self.grown_cells(grid, occupied);
        cells
            .entry(from)
            .or_insert_with(|| Cells::of(&self.panels[from]));
        nearest(&cells, from, direction, grid, true)
    }
}

/// The candidate in `cells` nearest to `from` in `direction`. Panels beside
/// `from` win, by the gap between them, then how far their centres lie
/// apart, then how much span they share, then the upper or left one. When
/// none is beside and `fallback` is set, the candidate whose centre is
/// nearest wins.
fn nearest(
    cells: &BTreeMap<usize, Cells>,
    from: usize,
    direction: Direction,
    grid: Grid,
    fallback: bool,
) -> Option<usize> {
    let origin = cells[&from].toward(direction, grid);
    let ahead: Vec<(usize, Toward)> = cells
        .iter()
        .filter(|&(&i, _)| i != from)
        .map(|(&i, c)| (i, c.toward(direction, grid)))
        .filter(|(_, t)| t.lies_ahead_of(&origin))
        .collect();
    let beside = ahead
        .iter()
        .filter(|(_, t)| t.shared_span(&origin) > 0)
        .min_by_key(|(i, t)| {
            (
                (t.along_start - origin.along_end).max(0),
                (t.along_centre() - origin.along_centre()).abs(),
                -t.shared_span(&origin),
                t.across_start,
                *i,
            )
        });
    if let Some((i, _)) = beside {
        return Some(*i);
    }
    if !fallback {
        return None;
    }
    ahead
        .iter()
        .min_by_key(|(i, t)| {
            let along = t.along_centre() - origin.along_centre();
            let across = t.across_centre() - origin.across_centre();
            (along * along + across * across, *i)
        })
        .map(|(i, _)| *i)
}

/// Cells turned so that `direction` points along increasing `along`.
/// Only `along` is ever flipped, never `across`, so a smaller
/// `across_start` is always the upper or left panel. Coordinates are
/// doubled so that centres stay whole numbers.
#[derive(Debug, Clone, Copy)]
struct Toward {
    along_start: i64,
    along_end: i64,
    across_start: i64,
    across_end: i64,
}

impl Toward {
    fn along_centre(&self) -> i64 {
        (self.along_start + self.along_end) / 2
    }

    fn across_centre(&self) -> i64 {
        (self.across_start + self.across_end) / 2
    }

    fn overlaps(&self, other: &Toward) -> bool {
        self.along_start < other.along_end
            && other.along_start < self.along_end
            && self.shared_span(other) > 0
    }

    fn lies_ahead_of(&self, origin: &Toward) -> bool {
        if self.overlaps(origin) {
            self.along_centre() > origin.along_centre()
        } else {
            self.along_start >= origin.along_end
        }
    }

    fn shared_span(&self, other: &Toward) -> i64 {
        (self.across_end.min(other.across_end) - self.across_start.max(other.across_start)).max(0)
    }
}

impl Cells {
    fn toward(self, direction: Direction, grid: Grid) -> Toward {
        let (x, y, w, h) = (
            2 * i64::from(self.x),
            2 * i64::from(self.y),
            2 * i64::from(self.w),
            2 * i64::from(self.h),
        );
        let (cols, rows) = (2 * i64::from(grid.cols), 2 * i64::from(grid.rows));
        let (along_start, along_len, across_start, across_len) = match direction {
            Direction::Right => (x, w, y, h),
            Direction::Left => (cols - x - w, w, y, h),
            Direction::Down => (y, h, x, w),
            Direction::Up => (rows - y - h, h, x, w),
        };
        Toward {
            along_start,
            along_end: along_start + along_len,
            across_start,
            across_end: across_start + across_len,
        }
    }
}
impl Stack {
    /// The frames of `count` windows sharing `area`, from the back window to
    /// the front one.
    pub fn cascade(self, area: Rect, count: usize) -> Vec<Rect> {
        let offset = self.offset as i32;
        let positions = count.min(self.depth as usize) as i32;
        let shrink = offset * (positions - 1).max(0);
        (0..count)
            .map(|i| {
                let shift = offset * (i as i32).min(positions - 1);
                Rect {
                    x: area.x + shift,
                    y: area.y + shift,
                    w: area.w - shrink,
                    h: area.h - shrink,
                }
            })
            .collect()
    }
}

#[cfg(test)]
mod tests;
