use std::collections::BTreeMap;
use std::str::FromStr;

use serde::Deserialize;

use crate::error::{Error, invalid};

mod columns;

/// How far panel coordinates run across and down a screen: a panel's `x`,
/// `y`, `w` and `h` are fractions of it.
// Integer bounds remain an internal navigation coordinate system. Actual frames
// are distributed directly from weights, without quantizing their proportions.
pub(crate) const EXTENT: u32 = 1 << 24;

/// A loaded and validated layout file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayoutFile {
    pub gap: Gap,
    pub stack: Stack,
    pub navigation: Navigation,
    pub layouts: BTreeMap<String, Layout>,
}

/// The panels of a layout, numbered across the top row first: panel number
/// `n` is at index `n - 1`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layout {
    pub panels: Vec<Panel>,
    pub(crate) columns: columns::Columns,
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

/// A panel's place on the screen, in units of which the screen is
/// [`EXTENT`] wide and high.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Panel {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
    pub alias: Option<String>,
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

    /// The panels below panel `index` in its column, nearest first: those
    /// it grows over, one after another, while they are empty.
    pub(crate) fn below(&self, index: usize) -> Vec<usize> {
        let origin = &self.panels[index];
        let mut below: Vec<usize> = (0..self.panels.len())
            .filter(|&i| self.panels[i].x == origin.x && self.panels[i].y > origin.y)
            .collect();
        below.sort_by_key(|&i| self.panels[i].y);
        below
    }
}

impl FromStr for LayoutFile {
    type Err = Error;

    fn from_str(src: &str) -> Result<Self, Self::Err> {
        let root: toml::Value = toml::from_str(src)?;
        if let Some(key) = grid_format_key(&root) {
            return Err(invalid(
                key,
                "belongs to the grid format, which is no longer read; write each layout as `columns` and `rows` weights",
            ));
        }
        columns::parse(src)
    }
}

/// The first key that only the grid format, which placed panels on cells
/// with `x`, `y`, `w` and `h`, had.
fn grid_format_key(root: &toml::Value) -> Option<String> {
    if let Some(key) = ["cols", "rows", "displays"]
        .into_iter()
        .find(|key| root.get(key).is_some())
    {
        return Some(key.to_owned());
    }
    root.get("layouts")?
        .as_table()?
        .iter()
        .find(|(_, layout)| layout.is_array())
        .map(|(name, _)| format!("layouts.{name}"))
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

#[cfg(test)]
mod tests;
