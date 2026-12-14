use super::*;
use crate::Rect;

// Integer bounds remain an internal navigation coordinate system. Actual frames
// are distributed directly from weights, without quantizing their proportions.
const EXTENT: u32 = 1 << 24;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Weight(u64);
impl Weight {
    fn value(self) -> f64 {
        f64::from_bits(self.0)
    }
}
impl<'de> Deserialize<'de> for Weight {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = f64::deserialize(deserializer)?;
        if !value.is_finite() || value <= 0. {
            return Err(serde::de::Error::custom(
                "weights must be finite and positive",
            ));
        }
        Ok(Self(value.to_bits()))
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Definition {
    columns: Vec<Weight>,
    rows: Vec<Weight>,
    #[serde(default)]
    aliases: BTreeMap<String, usize>,
}
impl Definition {
    fn columns(self) -> Result<Columns, Error> {
        if self.columns.is_empty() || self.rows.is_empty() {
            return Err(invalid("columns", "columns and rows must not be empty"));
        }
        let count = self.columns.len() * self.rows.len();
        let mut names = vec![None; count];
        for (alias, number) in self.aliases {
            if !(1..=count).contains(&number) {
                return Err(invalid(
                    "aliases",
                    format!("`{alias}` names panel {number}, which the layout does not have"),
                ));
            }
            if names[number - 1].replace(alias).is_some() {
                return Err(invalid("aliases", "a panel has at most one alias"));
            }
        }
        let width = self.columns.len();
        Ok(Columns {
            columns: self
                .columns
                .iter()
                .enumerate()
                .map(|(column, &weight)| Column {
                    weight,
                    panels: self
                        .rows
                        .iter()
                        .enumerate()
                        .map(|(row, &weight)| WeightedPanel {
                            weight,
                            alias: names[row * width + column].take(),
                        })
                        .collect(),
                })
                .collect(),
        })
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Columns {
    columns: Vec<Column>,
}
#[derive(Debug, Clone, PartialEq, Eq)]
struct Column {
    weight: Weight,
    panels: Vec<WeightedPanel>,
}
#[derive(Debug, Clone, PartialEq, Eq)]
struct WeightedPanel {
    weight: Weight,
    alias: Option<String>,
}
#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
struct File {
    gravity: bool,
    #[serde(deserialize_with = "parse_gap")]
    gap: RawGap,
    stack: RawStack,
    navigation: Navigation,
    layouts: BTreeMap<String, Definition>,
}
fn parse_gap<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<RawGap, D::Error> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct PartialGap {
        outer: Option<u32>,
        inner: Option<u32>,
    }
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Value {
        Both(u32),
        Sides(PartialGap),
    }
    Ok(match Value::deserialize(deserializer)? {
        Value::Both(n) => RawGap::Both(n),
        Value::Sides(s) => RawGap::Sides(RawSides {
            outer: s.outer.unwrap_or(20),
            inner: s.inner.unwrap_or(16),
        }),
    })
}

impl Default for File {
    fn default() -> Self {
        Self {
            gravity: true,
            gap: RawGap::Sides(RawSides {
                outer: 20,
                inner: 16,
            }),
            stack: RawStack::default(),
            navigation: Navigation::default(),
            layouts: BTreeMap::new(),
        }
    }
}
fn sum(weights: impl Iterator<Item = f64>) -> Result<f64, Error> {
    let sum: f64 = weights.sum();
    if !sum.is_finite() || sum <= 0. {
        return Err(invalid(
            "columns",
            "weights must have a finite positive sum",
        ));
    }
    Ok(sum)
}
impl Columns {
    fn layout(self, gravity: Gravity) -> Result<Layout, Error> {
        let width = sum(self.columns.iter().map(|c| c.weight.value()))?;
        let mut panels = Vec::new();
        let mut numbering = Vec::new();
        let mut left = 0.;
        for column in &self.columns {
            let height = sum(column.panels.iter().map(|p| p.weight.value()))?;
            let right = left + column.weight.value() / width;
            let mut top = 0.;
            for panel in &column.panels {
                let bottom = top + panel.weight.value() / height;
                let x = (left * f64::from(EXTENT)).round() as u32;
                let y = (top * f64::from(EXTENT)).round() as u32;
                let end_x = (right * f64::from(EXTENT)).round() as u32;
                let end_y = (bottom * f64::from(EXTENT)).round() as u32;
                if let Some(alias) = &panel.alias {
                    check_name("alias", alias)?;
                    if !alias.starts_with(|c: char| c.is_ascii_alphabetic())
                        || panels
                            .iter()
                            .any(|p: &Panel| p.alias.as_ref() == Some(alias))
                    {
                        return Err(invalid(
                            "alias",
                            "aliases must begin with a letter and be unique within the layout",
                        ));
                    }
                }
                numbering.push((top, left));
                panels.push(Panel {
                    x,
                    y,
                    w: end_x - x,
                    h: end_y - y,
                    alias: panel.alias.clone(),
                    gravity,
                });
                top = bottom;
            }
            left = right;
        }
        let mut numbered: Vec<_> = numbering.into_iter().zip(panels).collect();
        numbered.sort_by(|a, b| a.0.0.total_cmp(&b.0.0).then(a.0.1.total_cmp(&b.0.1)));
        let panels = numbered.into_iter().map(|(_, panel)| panel).collect();
        Ok(Layout {
            panels,
            columns: Some(self),
        })
    }
    fn indexed(&self) -> Vec<(usize, usize, f64, f64)> {
        let mut positions = Vec::new();
        let width: f64 = self.columns.iter().map(|c| c.weight.value()).sum();
        let mut x = 0.;
        for (ci, col) in self.columns.iter().enumerate() {
            let total: f64 = col.panels.iter().map(|p| p.weight.value()).sum();
            let mut y = 0.;
            for (pi, panel) in col.panels.iter().enumerate() {
                positions.push((ci, pi, x, y));
                y += panel.weight.value() / total;
            }
            x += col.weight.value() / width;
        }
        positions.sort_by(|a, b| a.3.total_cmp(&b.3).then(a.2.total_cmp(&b.2)));
        positions
    }
    pub(crate) fn areas(
        &self,
        gap: Gap,
        screen: Rect,
        occupied: &BTreeSet<usize>,
        gravity: bool,
    ) -> BTreeMap<usize, Rect> {
        let horizontal = spans(
            screen.x,
            screen.w,
            gap,
            self.columns.iter().map(|c| c.weight.value()),
        );
        let vertical: Vec<_> = self
            .columns
            .iter()
            .map(|c| {
                spans(
                    screen.y,
                    screen.h,
                    gap,
                    c.panels.iter().map(|p| p.weight.value()),
                )
            })
            .collect();
        let indices = self.indexed();
        occupied
            .iter()
            .filter_map(|&index| {
                let &(ci, pi, _, _) = indices.get(index)?;
                let (x, w) = horizontal[ci];
                let (y, mut h) = vertical[ci][pi];
                if gravity {
                    for (next, &(start, height)) in vertical[ci].iter().enumerate().skip(pi + 1) {
                        if indices
                            .iter()
                            .enumerate()
                            .any(|(i, p)| p.0 == ci && p.1 == next && occupied.contains(&i))
                        {
                            break;
                        }
                        h = start + height - y;
                    }
                }
                (w > 0 && h > 0).then_some((index, Rect { x, y, w, h }))
            })
            .collect()
    }
}
fn spans(start: i32, length: i32, gap: Gap, weights: impl Iterator<Item = f64>) -> Vec<(i32, i32)> {
    let weights: Vec<_> = weights.collect();
    let inner = f64::from(gap.inner);
    let outer = f64::from(gap.outer);
    let usable = f64::from(length) - 2. * outer - inner * (weights.len() - 1) as f64;
    if usable <= 0. {
        return vec![(start, 0); weights.len()];
    }
    let sum: f64 = weights.iter().sum();
    let mut consumed = 0.;
    weights
        .iter()
        .enumerate()
        .map(|(i, &weight)| {
            let left = outer + usable * consumed + i as f64 * inner;
            consumed += weight / sum;
            let right = outer + usable * consumed + i as f64 * inner;
            (
                start.saturating_add(left.round() as i32),
                right.round() as i32 - left.round() as i32,
            )
        })
        .collect()
}
pub(super) fn parse(text: &str) -> Result<LayoutFile, Error> {
    let raw: File = toml::from_str(text)?;
    let gravity = if raw.gravity {
        Gravity::Down
    } else {
        Gravity::None
    };
    let mut layouts = BTreeMap::new();
    const THREE: &[[&str; 2]] = &[
        ["insert", "delete"],
        ["home", "end"],
        ["pageup", "pagedown"],
    ];
    const TWO: &[[&str; 2]] = &[["insert", "delete"], ["pageup", "pagedown"]];
    for (name, widths, rows, keys) in [
        ("wide", vec![1., 1., 1.], 2, THREE),
        ("wide-center", vec![1., 2., 1.], 2, THREE),
        ("standard", vec![1., 1.], 2, TWO),
        ("standard-left", vec![2., 1.], 2, TWO),
        ("standard-right", vec![1., 2.], 2, TWO),
        ("portrait", vec![1.], 3, &[]),
    ] {
        let width = widths.len();
        let definition = Definition {
            aliases: keys
                .iter()
                .enumerate()
                .flat_map(|(column, names)| {
                    names
                        .iter()
                        .enumerate()
                        .map(move |(row, alias)| ((*alias).to_owned(), row * width + column + 1))
                })
                .collect(),
            columns: widths
                .iter()
                .map(|&value: &f64| Weight(value.to_bits()))
                .collect(),
            rows: vec![Weight(1f64.to_bits()); rows],
        };
        layouts.insert(name.to_owned(), definition.columns()?.layout(gravity)?);
    }
    for (name, definition) in raw.layouts {
        check_name("layouts", &name)?;
        if layouts.contains_key(&name) {
            return Err(invalid(
                "layouts",
                format!("`{name}` is a reserved built-in layout"),
            ));
        }
        layouts.insert(name, definition.columns()?.layout(gravity)?);
    }
    let gap = match raw.gap {
        RawGap::Both(n) => Gap { outer: n, inner: n },
        RawGap::Sides(s) => Gap {
            outer: s.outer,
            inner: s.inner,
        },
    };
    let stack = Stack {
        offset: raw.stack.offset.unwrap_or(12),
        depth: raw.stack.depth.unwrap_or(4),
    };
    if stack.depth == 0 {
        return Err(invalid("stack.depth", "must be 1 or more"));
    }
    Ok(LayoutFile {
        grid: Grid {
            cols: EXTENT,
            rows: EXTENT,
        },
        gravity,
        gap,
        stack,
        navigation: raw.navigation,
        displays: BTreeMap::new(),
        layouts,
        warnings: Vec::new(),
    })
}
