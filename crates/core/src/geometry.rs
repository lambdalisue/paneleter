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
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

/// A point in the same logical pixels as [`Rect`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

impl Rect {
    pub fn contains(&self, point: Point) -> bool {
        (self.x..self.x + self.w).contains(&point.x) && (self.y..self.y + self.h).contains(&point.y)
    }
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
    /// The panels with maximal overlap in normalized screen coordinates.
    /// Integer common coordinates avoid rounding ties differently when the
    /// old and new layouts use different grids.
    pub fn overlap_targets(&self, grid: Grid, old: &Panel, old_grid: Grid) -> Vec<usize> {
        let overlap = |a: u32, len_a: u32, scale_a: u32, b: u32, len_b: u32, scale_b: u32| {
            let start =
                (u128::from(a) * u128::from(scale_a)).max(u128::from(b) * u128::from(scale_b));
            let end = ((u128::from(a) + u128::from(len_a)) * u128::from(scale_a))
                .min((u128::from(b) + u128::from(len_b)) * u128::from(scale_b));
            end.saturating_sub(start)
        };
        let areas: Vec<_> = self
            .panels
            .iter()
            .map(|panel| {
                overlap(old.x, old.w, grid.cols, panel.x, panel.w, old_grid.cols)
                    * overlap(old.y, old.h, grid.rows, panel.y, panel.h, old_grid.rows)
            })
            .collect();
        let maximum = areas.iter().copied().max().unwrap_or(0);
        areas
            .into_iter()
            .enumerate()
            .filter_map(|(index, area)| (maximum > 0 && area == maximum).then_some(index))
            .collect()
    }

    /// Finds the base panel containing the window center, or the nearest
    /// rectangle when the center lies in a gap or outside the panels.
    pub fn panel_at_center(
        &self,
        grid: Grid,
        gap: Gap,
        screen: Rect,
        frame: Rect,
    ) -> Option<usize> {
        if frame.w <= 0 || frame.h <= 0 || screen.w <= 0 || screen.h <= 0 {
            return None;
        }
        let cx = 2 * i64::from(frame.x) + i64::from(frame.w);
        let cy = 2 * i64::from(frame.y) + i64::from(frame.h);
        let base_areas = self
            .columns
            .as_ref()
            .map(|columns| columns.areas(gap, screen, &(0..self.panels.len()).collect(), false));
        self.panels
            .iter()
            .enumerate()
            .min_by_key(|(index, panel)| {
                let area = match &base_areas {
                    Some(areas) => *areas.get(index).unwrap_or(&Rect {
                        x: 0,
                        y: 0,
                        w: 0,
                        h: 0,
                    }),
                    None => to_pixels(Cells::of(panel), grid, gap, screen),
                };
                let left = 2 * i64::from(area.x);
                let top = 2 * i64::from(area.y);
                let right = left + 2 * i64::from(area.w);
                let bottom = top + 2 * i64::from(area.h);
                let contains = left <= cx && cx < right && top <= cy && cy < bottom;
                let dx = i128::from((left - cx).max(cx - right).max(0));
                let dy = i128::from((top - cy).max(cy - bottom).max(0));
                (!contains, dx * dx + dy * dy, *index)
            })
            .map(|(index, _)| index)
    }

    /// The area on `screen` of each occupied panel, keyed by panel index:
    /// its own cells grown by gravity over the empty panels it borrows.
    pub fn areas(
        &self,
        grid: Grid,
        gap: Gap,
        screen: Rect,
        occupied: &BTreeSet<usize>,
    ) -> BTreeMap<usize, Rect> {
        if let Some(columns) = &self.columns {
            return columns.areas(
                gap,
                screen,
                occupied,
                self.panels
                    .first()
                    .is_some_and(|p| p.gravity == crate::Gravity::Down),
            );
        }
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
    let across = Axis::new(screen.x, screen.w, grid.cols, gap);
    let down = Axis::new(screen.y, screen.h, grid.rows, gap);
    let (x, w) = across.span(cells.x, cells.w);
    let (y, h) = down.span(cells.y, cells.h);
    Rect { x, y, w, h }
}

/// One direction of the grid on the screen.
struct Axis {
    start: i32,
    length: i32,
    count: u32,
    outer: f64,
    inner: f64,
}

impl Axis {
    /// Gaps may take at most half of the length, and are scaled down
    /// together when they would take more, so a gap too large for a small
    /// screen still leaves every cell a size instead of a zero or negative
    /// one.
    fn new(start: i32, length: i32, count: u32, gap: Gap) -> Self {
        let (mut outer, mut inner) = (f64::from(gap.outer), f64::from(gap.inner));
        let total = 2.0 * outer + f64::from(count.saturating_sub(1)) * inner;
        let allowed = f64::from(length.max(0)) / 2.0;
        if total > allowed {
            let scale = allowed / total;
            outer *= scale;
            inner *= scale;
        }
        Axis {
            start,
            length,
            count,
            outer,
            inner,
        }
    }

    /// Where cell line `line` falls, counting the inner gap after each cell
    /// as part of it. Lines are rounded one by one, so leftover pixels are
    /// spread over the cells and adjacent panels share their edges.
    fn line(&self, line: u32) -> i32 {
        let pitch =
            (f64::from(self.length) - 2.0 * self.outer + self.inner) / f64::from(self.count);
        self.start + (self.outer + f64::from(line) * pitch).round() as i32
    }

    fn span(&self, first: u32, cells: u32) -> (i32, i32) {
        let start = self.line(first);
        let end = self.line(first + cells) - self.inner.round() as i32;
        (start, end - start)
    }
}

impl Layout {
    /// The panel a window in panel `from` moves to: the nearest panel lying
    /// beside it in `direction`, empty or not.
    pub fn move_target(&self, from: usize, direction: Direction) -> Option<usize> {
        let bounds: BTreeMap<usize, Bounds> = self
            .panels
            .iter()
            .enumerate()
            .map(|(i, panel)| (i, Cells::of(panel).into()))
            .collect();
        nearest(&bounds, from, direction, false)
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
        let bounds: BTreeMap<usize, Bounds> =
            cells.into_iter().map(|(i, c)| (i, c.into())).collect();
        nearest(&bounds, from, direction, true)
    }
}

/// A rectangle in any unit, for finding neighbours.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Bounds {
    pub(crate) x: i64,
    pub(crate) y: i64,
    pub(crate) w: i64,
    pub(crate) h: i64,
}

impl From<Cells> for Bounds {
    fn from(cells: Cells) -> Self {
        Bounds {
            x: cells.x.into(),
            y: cells.y.into(),
            w: cells.w.into(),
            h: cells.h.into(),
        }
    }
}

impl From<Rect> for Bounds {
    fn from(rect: Rect) -> Self {
        Bounds {
            x: rect.x.into(),
            y: rect.y.into(),
            w: rect.w.into(),
            h: rect.h.into(),
        }
    }
}

/// The candidate in `items` nearest to `from` in `direction`. Candidates
/// beside `from` win, by the gap between them, then how far their centres
/// lie apart, then how much span they share, then the upper or left one.
/// When none is beside and `fallback` is set, the candidate whose centre is
/// nearest wins.
pub(crate) fn nearest<K: Ord + Copy>(
    items: &BTreeMap<K, Bounds>,
    from: K,
    direction: Direction,
    fallback: bool,
) -> Option<K> {
    let origin = items.get(&from)?.toward(direction);
    let ahead: Vec<(K, Toward)> = items
        .iter()
        .filter(|&(&k, _)| k != from)
        .map(|(&k, b)| (k, b.toward(direction)))
        .filter(|(_, t)| t.lies_ahead_of(&origin))
        .collect();
    let beside = ahead
        .iter()
        .filter(|(_, t)| t.shared_span(&origin) > 0)
        .min_by_key(|(k, t)| {
            (
                (t.along_start - origin.along_end).max(0),
                (t.along_centre() - origin.along_centre()).abs(),
                -t.shared_span(&origin),
                t.across_start,
                *k,
            )
        });
    if let Some((k, _)) = beside {
        return Some(*k);
    }
    if !fallback {
        return None;
    }
    ahead
        .iter()
        .min_by_key(|(k, t)| {
            let along = t.along_centre() - origin.along_centre();
            let across = t.across_centre() - origin.across_centre();
            (along * along + across * across, *k)
        })
        .map(|(k, _)| *k)
}

/// Bounds turned so that `direction` points along increasing `along`.
/// Only `along` is ever flipped, never `across`, so a smaller
/// `across_start` is always the upper or left one. Coordinates are doubled
/// so that centres stay whole numbers.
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

impl Bounds {
    fn toward(self, direction: Direction) -> Toward {
        let (x, y, w, h) = (2 * self.x, 2 * self.y, 2 * self.w, 2 * self.h);
        let (along_start, along_len, across_start, across_len) = match direction {
            Direction::Right => (x, w, y, h),
            Direction::Left => (-(x + w), w, y, h),
            Direction::Down => (y, h, x, w),
            Direction::Up => (-(y + h), h, x, w),
        };
        Toward {
            along_start,
            along_end: along_start + along_len,
            across_start,
            across_end: across_start + across_len,
        }
    }
}

impl Layout {
    /// The panel a window enters by when it arrives from another display
    /// moving in `direction`: among the panels on the edge it crosses, the
    /// one nearest across the direction to `from`, its panel on the display
    /// it left.
    pub fn entry_panel(&self, from: &Panel, direction: Direction, grid: Grid) -> Option<usize> {
        let across = |panel: &Panel| match direction {
            Direction::Left | Direction::Right => (2 * panel.y + panel.h, panel.y),
            Direction::Up | Direction::Down => (2 * panel.x + panel.w, panel.x),
        };
        let (from_centre, _) = across(from);
        self.panels
            .iter()
            .enumerate()
            .filter(|(_, panel)| match direction {
                Direction::Left => panel.x + panel.w == grid.cols,
                Direction::Right => panel.x == 0,
                Direction::Up => panel.y + panel.h == grid.rows,
                Direction::Down => panel.y == 0,
            })
            .min_by_key(|(i, panel)| {
                let (centre, start) = across(panel);
                (centre.abs_diff(from_centre), start, *i)
            })
            .map(|(i, _)| i)
    }
}

impl Stack {
    /// The frames of `count` windows sharing `area`, from the back window to
    /// the front one.
    pub fn cascade(self, area: Rect, count: usize) -> Vec<Rect> {
        let positions = count.min(self.depth as usize) as i32;
        let steps = (positions - 1).max(0);
        // The cascade may shrink a window by at most half of the area's
        // shorter side, so an offset too large for a small panel still leaves
        // every window a usable size instead of a zero or negative one.
        let limit = (area.w.min(area.h).max(0) / 2)
            .checked_div(steps)
            .unwrap_or(0);
        let offset = i32::try_from(self.offset).unwrap_or(i32::MAX).min(limit);
        let shrink = offset * steps;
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
