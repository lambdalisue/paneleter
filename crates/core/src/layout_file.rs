use std::collections::{BTreeMap, BTreeSet};
use std::str::FromStr;

use serde::Deserialize;

use crate::error::{Error, invalid};

mod columns;

/// A loaded and validated layout file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayoutFile {
    pub grid: Grid,
    pub gravity: Gravity,
    pub gap: Gap,
    pub stack: Stack,
    pub navigation: Navigation,
    pub displays: BTreeMap<String, Display>,
    pub layouts: BTreeMap<String, Layout>,
    /// What is allowed but often a mistake, for the caller to report.
    pub warnings: Vec<Warning>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("`{key}` {problem}")]
pub struct Warning {
    pub key: String,
    pub problem: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Grid {
    pub cols: u32,
    pub rows: u32,
}

/// The layouts a display switches among, the first in effect.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Display {
    pub matches: Option<String>,
    pub layouts: Vec<String>,
}

/// The panels of a layout, in the order written: panel number `n` is at
/// index `n - 1`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layout {
    pub panels: Vec<Panel>,
    pub(crate) columns: Option<columns::Columns>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Gravity {
    Down,
    Up,
    Left,
    Right,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Gap {
    pub outer: u32,
    pub inner: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stack {
    pub offset: u32,
    pub depth: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Navigation {
    pub focus_cross_display: bool,
    pub move_cross_display: bool,
}

impl Default for Navigation {
    fn default() -> Self {
        Self {
            focus_cross_display: true,
            move_cross_display: false,
        }
    }
}

/// A panel with its gravity resolved against the top level's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Panel {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
    pub alias: Option<String>,
    pub gravity: Gravity,
}

impl LayoutFile {
    /// The entry that applies to the display the system calls `name`, or
    /// `None` when paneleter leaves that display alone.
    pub fn display(&self, name: impl AsRef<str>) -> Option<&Display> {
        let name = name.as_ref();
        let mut fallback = None;
        for display in self.displays.values() {
            match &display.matches {
                Some(matches) if matches == name => return Some(display),
                Some(_) => {}
                None => fallback = Some(display),
            }
        }
        fallback
    }
}

impl Layout {
    /// The index of the panel that `reference`, a panel number or an
    /// alias, names in this layout.
    pub fn panel(&self, reference: impl AsRef<str>) -> Option<usize> {
        let reference = reference.as_ref();
        match reference.parse::<usize>() {
            Ok(number) => (1..=self.panels.len())
                .contains(&number)
                .then(|| number - 1),
            Err(_) => self
                .panels
                .iter()
                .position(|panel| panel.alias.as_deref() == Some(reference)),
        }
    }

    /// The panels that panel `index` grows over in its gravity direction,
    /// step by step: each step is the set of panels that together cover its
    /// span next to the area reached so far, ordered across the span.
    /// Taking a step needs every panel of it, and of the steps before it,
    /// empty.
    pub(crate) fn borrow_steps(&self, grid: Grid, index: usize) -> Vec<Vec<usize>> {
        let gravity = self.panels[index].gravity;
        let Some(origin) = Oriented::new(&self.panels[index], gravity, grid) else {
            return Vec::new();
        };
        let mut steps = Vec::new();
        let mut reached = origin.along_end();
        loop {
            let mut step: Vec<(usize, Oriented)> = self
                .panels
                .iter()
                .enumerate()
                .filter_map(|(i, panel)| Some((i, Oriented::new(panel, gravity, grid)?)))
                .filter(|(_, o)| o.along_start == reached && o.crosses(&origin))
                .collect();
            step.sort_by_key(|(_, o)| o.across_start);
            let Some(&(_, first)) = step.first() else {
                break;
            };
            // Each panel must start where the previous one ends, so the step
            // tiles the span with neither a hole nor an overlap.
            let mut covered = origin.across_start;
            let lines_up = step.iter().all(|(_, o)| {
                let next = o.across_start == covered && o.along_len == first.along_len;
                covered = o.across_end();
                next
            }) && covered == origin.across_end();
            if !lines_up {
                break;
            }
            steps.push(step.into_iter().map(|(i, _)| i).collect());
            reached += first.along_len;
        }
        steps
    }
}

/// A panel in coordinates where its gravity points along increasing
/// `along`.
#[derive(Debug, Clone, Copy)]
struct Oriented {
    across_start: u64,
    across_len: u64,
    along_start: u64,
    along_len: u64,
}

impl Oriented {
    /// `None` for a gravity that never grows.
    fn new(panel: &Panel, gravity: Gravity, grid: Grid) -> Option<Self> {
        let (x, y, w, h) = (
            u64::from(panel.x),
            u64::from(panel.y),
            u64::from(panel.w),
            u64::from(panel.h),
        );
        let (cols, rows) = (u64::from(grid.cols), u64::from(grid.rows));
        let (across_start, across_len, along_start, along_len) = match gravity {
            Gravity::Down => (x, w, y, h),
            Gravity::Up => (x, w, rows - y - h, h),
            Gravity::Right => (y, h, x, w),
            Gravity::Left => (y, h, cols - x - w, w),
            Gravity::None => return None,
        };
        Some(Oriented {
            across_start,
            across_len,
            along_start,
            along_len,
        })
    }

    fn across_end(&self) -> u64 {
        self.across_start + self.across_len
    }

    fn along_end(&self) -> u64 {
        self.along_start + self.along_len
    }

    fn crosses(&self, other: &Oriented) -> bool {
        self.across_start < other.across_end() && other.across_start < self.across_end()
    }
}

impl FromStr for LayoutFile {
    type Err = Error;

    fn from_str(src: &str) -> Result<Self, Self::Err> {
        let root: toml::Value = toml::from_str(src)?;
        let legacy = root.get("cols").is_some()
            || root.get("rows").is_some()
            || root.get("displays").is_some()
            || root
                .get("layouts")
                .and_then(toml::Value::as_table)
                .is_some_and(|layouts| layouts.values().any(toml::Value::is_array));
        if !legacy {
            return columns::parse(src);
        }
        let raw: RawConfig = toml::from_str(src)?;
        let grid = Grid {
            cols: raw.cols,
            rows: raw.rows,
        };
        if grid.cols == 0 {
            return Err(invalid("cols", "must be 1 or more"));
        }
        if grid.rows == 0 {
            return Err(invalid("rows", "must be 1 or more"));
        }
        let stack = Stack {
            offset: raw.stack.offset.unwrap_or(12),
            depth: raw.stack.depth.unwrap_or(4),
        };
        if stack.depth == 0 {
            return Err(invalid("stack.depth", "must be 1 or more"));
        }
        let gap = match raw.gap {
            RawGap::Both(gap) => Gap {
                outer: gap,
                inner: gap,
            },
            RawGap::Sides(RawSides { outer, inner }) => Gap { outer, inner },
        };
        if raw.layouts.is_empty() {
            return Err(invalid("layouts", "must hold at least one layout"));
        }
        let mut warnings = Vec::new();
        let layouts = raw
            .layouts
            .into_iter()
            .map(|(name, panels)| {
                let key = format!("layouts.{name}");
                check_name(&key, &name)?;
                let layout = validate_layout(&key, panels, grid, raw.gravity, &mut warnings)?;
                Ok((name, layout))
            })
            .collect::<Result<BTreeMap<_, _>, Error>>()?;
        let displays = match raw.displays {
            Some(displays) => validate_displays(displays, &layouts)?,
            None => default_displays(&layouts)?,
        };
        Ok(LayoutFile {
            grid,
            gravity: raw.gravity,
            gap,
            stack,
            navigation: raw.navigation,
            displays,
            layouts,
            warnings,
        })
    }
}

fn check_name(key: &str, name: &str) -> Result<(), Error> {
    let allowed = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
    if name.is_empty() || !name.chars().all(allowed) {
        return Err(invalid(
            key,
            "has a name other than ASCII letters, digits, `-` and `_`",
        ));
    }
    Ok(())
}

fn validate_layout(
    key: &str,
    raw: Vec<RawPanel>,
    grid: Grid,
    gravity: Gravity,
    warnings: &mut Vec<Warning>,
) -> Result<Layout, Error> {
    if raw.is_empty() {
        return Err(invalid(key, "must hold at least one panel"));
    }
    let mut panels: Vec<Panel> = Vec::with_capacity(raw.len());
    for (index, panel) in raw.into_iter().enumerate() {
        let number = index + 1;
        if panel.w == 0 || panel.h == 0 {
            return Err(invalid(
                key,
                format!("panel {number} must be at least 1 cell wide and high"),
            ));
        }
        let outside = u64::from(panel.x) + u64::from(panel.w) > u64::from(grid.cols)
            || u64::from(panel.y) + u64::from(panel.h) > u64::from(grid.rows);
        if outside {
            return Err(invalid(
                key,
                format!(
                    "panel {number} does not fit in the {}x{} grid",
                    grid.cols, grid.rows
                ),
            ));
        }
        if let Some(alias) = &panel.alias {
            let starts_with_letter = alias.starts_with(|c: char| c.is_ascii_alphabetic());
            if !starts_with_letter || check_name(key, alias).is_err() {
                return Err(invalid(
                    key,
                    format!(
                        "panel {number} has the alias \"{alias}\"; an alias begins with an ASCII letter and holds only letters, digits, `-` and `_`"
                    ),
                ));
            }
            if let Some(other) = panels.iter().position(|p| p.alias.as_ref() == Some(alias)) {
                return Err(invalid(
                    key,
                    format!(
                        "panel {number} has the alias \"{alias}\" as panel {} does",
                        other + 1
                    ),
                ));
            }
        }
        for (other, _) in panels
            .iter()
            .enumerate()
            .filter(|(_, p)| overlap(p, &panel))
        {
            warnings.push(Warning {
                key: key.to_owned(),
                problem: format!("panel {number} overlaps panel {}", other + 1),
            });
        }
        panels.push(Panel {
            x: panel.x,
            y: panel.y,
            w: panel.w,
            h: panel.h,
            alias: panel.alias,
            gravity: panel.gravity.unwrap_or(gravity),
        });
    }
    let layout = Layout {
        panels,
        columns: None,
    };
    check_rivals(key, &layout, grid)?;
    Ok(layout)
}

fn overlap(a: &Panel, b: &RawPanel) -> bool {
    a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h
}

/// Rejects a layout where two panels can be occupied while everything
/// between each of them and one empty panel is empty.
fn check_rivals(key: &str, layout: &Layout, grid: Grid) -> Result<(), Error> {
    let mut claims: BTreeMap<usize, Vec<(usize, BTreeSet<usize>)>> = BTreeMap::new();
    for borrower in 0..layout.panels.len() {
        let mut path = BTreeSet::new();
        for step in layout.borrow_steps(grid, borrower) {
            path.extend(step.iter().copied());
            for &target in &step {
                claims
                    .entry(target)
                    .or_default()
                    .push((borrower, path.clone()));
            }
        }
    }
    for (target, claims) in &claims {
        for (i, (a, path_a)) in claims.iter().enumerate() {
            for (b, path_b) in &claims[i + 1..] {
                if !path_a.contains(b) && !path_b.contains(a) {
                    return Err(invalid(
                        key,
                        format!(
                            "lets panel {} and panel {} both grow over panel {}",
                            a + 1,
                            b + 1,
                            target + 1
                        ),
                    ));
                }
            }
        }
    }
    Ok(())
}

fn validate_displays(
    raw: BTreeMap<String, RawDisplay>,
    layouts: &BTreeMap<String, Layout>,
) -> Result<BTreeMap<String, Display>, Error> {
    let mut matched: BTreeMap<Option<&str>, &str> = BTreeMap::new();
    for (name, display) in &raw {
        let key = format!("displays.{name}");
        check_name(&key, name)?;
        let layouts_key = format!("{key}.layouts");
        if display.layouts.is_empty() {
            return Err(invalid(layouts_key, "must list at least one layout"));
        }
        let mut seen = BTreeSet::new();
        for layout in &display.layouts {
            if !layouts.contains_key(layout) {
                return Err(invalid(
                    &layouts_key,
                    format!("lists `{layout}`, which is not a layout"),
                ));
            }
            if !seen.insert(layout) {
                return Err(invalid(&layouts_key, format!("lists `{layout}` twice")));
            }
        }
        if let Some(other) = matched.insert(display.matches.as_deref(), name) {
            let problem = match &display.matches {
                Some(matches) => format!("matches \"{matches}\" as `displays.{other}` does"),
                None => format!("leaves `match` out as `displays.{other}` does"),
            };
            return Err(invalid(key, problem));
        }
    }
    Ok(raw
        .into_iter()
        .map(|(name, display)| {
            (
                name,
                Display {
                    matches: display.matches,
                    layouts: display.layouts,
                },
            )
        })
        .collect())
}

/// Every display uses the only layout when `displays` is left out.
fn default_displays(
    layouts: &BTreeMap<String, Layout>,
) -> Result<BTreeMap<String, Display>, Error> {
    let mut names = layouts.keys();
    match (names.next(), names.next()) {
        (Some(only), None) => Ok(BTreeMap::from([(
            "default".to_owned(),
            Display {
                matches: None,
                layouts: vec![only.clone()],
            },
        )])),
        _ => Err(invalid(
            "displays",
            "is required when there is more than one layout",
        )),
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawConfig {
    #[serde(default = "default_cols")]
    cols: u32,
    #[serde(default = "default_rows")]
    rows: u32,
    #[serde(default = "default_gravity")]
    gravity: Gravity,
    #[serde(default)]
    gap: RawGap,
    #[serde(default)]
    stack: RawStack,
    #[serde(default)]
    navigation: Navigation,
    displays: Option<BTreeMap<String, RawDisplay>>,
    layouts: BTreeMap<String, Vec<RawPanel>>,
}

fn default_cols() -> u32 {
    16
}

fn default_rows() -> u32 {
    8
}

fn default_gravity() -> Gravity {
    Gravity::Down
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawDisplay {
    #[serde(rename = "match")]
    matches: Option<String>,
    layouts: Vec<String>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum RawGap {
    Both(u32),
    Sides(RawSides),
}

impl Default for RawGap {
    fn default() -> Self {
        RawGap::Both(0)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawSides {
    #[serde(default)]
    outer: u32,
    #[serde(default)]
    inner: u32,
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawStack {
    offset: Option<u32>,
    depth: Option<u32>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawPanel {
    x: u32,
    y: u32,
    w: u32,
    h: u32,
    alias: Option<String>,
    gravity: Option<Gravity>,
}

#[cfg(test)]
mod tests;
