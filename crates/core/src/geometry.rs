use std::collections::{BTreeMap, BTreeSet};

use crate::{EXTENT, Gap, Layout, Panel, Stack};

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

impl Layout {
    /// The panels with maximal overlap with `old`, a panel of another
    /// layout.
    pub fn overlap_targets(&self, old: &Panel) -> Vec<usize> {
        let overlap = |a: u32, len_a: u32, b: u32, len_b: u32| {
            (u64::from(a) + u64::from(len_a))
                .min(u64::from(b) + u64::from(len_b))
                .saturating_sub(u64::from(a.max(b)))
        };
        let areas: Vec<_> = self
            .panels
            .iter()
            .map(|panel| {
                overlap(old.x, old.w, panel.x, panel.w) * overlap(old.y, old.h, panel.y, panel.h)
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
    pub fn panel_at_center(&self, gap: Gap, screen: Rect, frame: Rect) -> Option<usize> {
        if frame.w <= 0 || frame.h <= 0 || screen.w <= 0 || screen.h <= 0 {
            return None;
        }
        let cx = 2 * i64::from(frame.x) + i64::from(frame.w);
        let cy = 2 * i64::from(frame.y) + i64::from(frame.h);
        let base_areas = self
            .columns
            .areas(gap, screen, &(0..self.panels.len()).collect(), false);
        (0..self.panels.len()).min_by_key(|index| {
            let area = *base_areas.get(index).unwrap_or(&Rect {
                x: 0,
                y: 0,
                w: 0,
                h: 0,
            });
            let left = 2 * i64::from(area.x);
            let top = 2 * i64::from(area.y);
            let right = left + 2 * i64::from(area.w);
            let bottom = top + 2 * i64::from(area.h);
            let contains = left <= cx && cx < right && top <= cy && cy < bottom;
            let dx = i128::from((left - cx).max(cx - right).max(0));
            let dy = i128::from((top - cy).max(cy - bottom).max(0));
            (!contains, dx * dx + dy * dy, *index)
        })
    }

    /// The area on `screen` of each occupied panel, keyed by panel index:
    /// its own area grown downward over the empty panels below it.
    pub fn areas(
        &self,
        gap: Gap,
        screen: Rect,
        occupied: &BTreeSet<usize>,
    ) -> BTreeMap<usize, Rect> {
        self.columns.areas(gap, screen, occupied, true)
    }

    /// The bounds each occupied panel covers once grown downward.
    fn grown(&self, occupied: &BTreeSet<usize>) -> BTreeMap<usize, Bounds> {
        occupied
            .iter()
            .filter(|&&index| index < self.panels.len())
            .map(|&index| {
                let mut bounds = Bounds::from(&self.panels[index]);
                for below in self
                    .below(index)
                    .into_iter()
                    .take_while(|i| !occupied.contains(i))
                {
                    let panel = &self.panels[below];
                    bounds.h = i64::from(panel.y) + i64::from(panel.h) - bounds.y;
                }
                (index, bounds)
            })
            .collect()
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
            .map(|(i, panel)| (i, panel.into()))
            .collect();
        nearest(&bounds, from, direction, false)
    }

    /// The occupied panel focus moves to from panel `from`, judging each
    /// occupied panel by the area it has grown to: the nearest beside it in
    /// `direction`, or else the nearest anywhere in that direction.
    pub fn focus_target(
        &self,
        occupied: &BTreeSet<usize>,
        from: usize,
        direction: Direction,
    ) -> Option<usize> {
        let mut bounds = self.grown(occupied);
        bounds
            .entry(from)
            .or_insert_with(|| (&self.panels[from]).into());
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

impl From<&Panel> for Bounds {
    fn from(panel: &Panel) -> Self {
        Bounds {
            x: panel.x.into(),
            y: panel.y.into(),
            w: panel.w.into(),
            h: panel.h.into(),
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
    pub fn entry_panel(&self, from: &Panel, direction: Direction) -> Option<usize> {
        let across = |panel: &Panel| match direction {
            Direction::Left | Direction::Right => (2 * panel.y + panel.h, panel.y),
            Direction::Up | Direction::Down => (2 * panel.x + panel.w, panel.x),
        };
        let (from_centre, _) = across(from);
        self.panels
            .iter()
            .enumerate()
            .filter(|(_, panel)| match direction {
                Direction::Left => panel.x + panel.w == EXTENT,
                Direction::Right => panel.x == 0,
                Direction::Up => panel.y + panel.h == EXTENT,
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
