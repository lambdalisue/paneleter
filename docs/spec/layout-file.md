# Layout definitions

A layout defines stable, non-overlapping places for windows. Geometry is
independent of display identity and resolution. Display rules assign available
layouts; the active selection is runtime state. See
[display policies](display-policies.md).

## Catalog and loading

Built-in presets and custom definitions form one named catalog. Built-in names
are reserved; a custom layout cannot replace them. The custom TOML file is
`paneleter/layouts.toml` under the configuration directory, or `--layouts PATH`.
A missing default file uses built-in definitions and default settings. An
explicitly selected file must exist. An empty file adds no custom layouts.

Saving a valid file reloads the definitions and reapplies affected layouts.
Invalid syntax, unknown keys, invalid names, or invalid proportions reject the
file and leave the last valid definitions and window assignments in effect.
A catalog change that would leave an active display policy referring to a
missing layout is rejected as well.

## Format

```toml
gap = { outer = 20, inner = 16 }
stack = { offset = 12, depth = 4 }
gravity = true

[navigation]
focus_cross_display = true
move_cross_display = false

[layouts.work]
columns = [
  { weight = 1, panels = [{ weight = 1, alias = "main" }] },
  { weight = 1, panels = [{ weight = 1 }, { weight = 1 }] },
]
```

Top-level fields:

| Field        | Type                         | Default                      | Meaning                              |
| ------------ | ---------------------------- | ---------------------------- | ------------------------------------ |
| `layouts`    | table                        | empty                        | Custom named definitions             |
| `gap`        | nonnegative integer or table | `{ outer = 20, inner = 16 }` | Outer and inter-panel gaps           |
| `stack`      | table                        | `{ offset = 12, depth = 4 }` | Cascade presentation                 |
| `gravity`    | boolean                      | `true`                       | Downward expansion into empty panels |
| `navigation` | table                        | see below                    | Cross-display navigation policy      |

Layout names and aliases use ASCII letters, digits, `-`, and `_`. Names are
nonempty. Aliases begin with a letter and are unique within a layout. A custom
name must not be a built-in name.

Each layout has exactly one field, `columns`, a nonempty array of column tables.
Each column has `weight` and `panels`. `panels` is a nonempty array of panel
tables, ordered from top to bottom. A panel has `weight` and optional `alias`.
All weights are required, finite, positive numbers. Each set of weights must
have a finite sum. Weights describe ratios within their own array; scaling all
weights in one array by the same positive factor preserves its proportions.

Columns run left to right and divide the usable width. Panels divide the usable
height of their own column. Each column fills the height of the display work
area. Panels cannot span columns, overlap, or reserve holes.

Panel numbers begin at 1, ordered by their normalized top edge, then by their
left edge, before gaps, gravity, or stacking. Equal vertical subdivisions thus
number panels across the top row before the next row. An alias belongs to that
base panel regardless of how much space it currently borrows.

## Gaps and stacking

`gap` accepts an integer setting both gaps, or a table with `outer` and `inner`.
Omitted members use their defaults. Gaps and offsets use logical display units
(points on macOS), not physical pixels.

Outer gaps separate panels from the work-area edges. Inner gaps separate
columns and adjacent panels in each column. They do not change the declared
ratios. A gap inside a borrowed area disappears while that area is borrowed.
An unusably small work area or excessive gaps are reported without applying
nonpositive window frames; assignments remain available for a usable work area.

`stack.offset` is a nonnegative integer; `stack.depth` is an integer of at least

1. Windows in a panel share a size, reduced to fit the visible cascade within
   its effective area. Offsets proceed right and down, with positions beyond the
   configured depth sharing the last position. Changing the front window reorders
   the cascade. See [panels](panels.md) for assignment and expansion behavior.

## Navigation

`navigation` accepts two independent booleans:

| Field                 | Default | Meaning                                                   |
| --------------------- | ------- | --------------------------------------------------------- |
| `focus_cross_display` | `true`  | Directional focus may continue to another display         |
| `move_cross_display`  | `false` | Directional move and swap may continue to another display |

Explicit display-navigation commands cross displays regardless of these flags.
Reloading the file applies navigation, gap, stack, and gravity changes without
restarting. There are no display selectors in this file.
