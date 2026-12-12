use std::collections::{BTreeMap, BTreeSet};

use crate::{Gap, Grid, Layout, Panel, Stack};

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
                (index, to_pixels(cells, grid, gap, screen))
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
