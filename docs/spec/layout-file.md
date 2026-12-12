# Layout file

paneleter reads its layouts from one TOML file. This document describes that
file in full, for the people who write it. Hotkeys live in a file of their
own.

## Where the file is

paneleter reads `paneleter/layouts.toml` under the user's configuration
directory: `$XDG_CONFIG_HOME`, or `~/.config` when it is unset, on macOS and
Linux; `%APPDATA%` on Windows. The daemon takes another path with
`--layouts`.

## Loading and reloading

paneleter watches the file and applies it each time it is saved. A file that
cannot be read, is not valid TOML, or breaks any rule below is reported, and
the layout that was in effect before stays in effect: windows do not move.
The report names the key at fault.

Some things are allowed but often a mistake; they are reported as warnings,
and the file is applied all the same.

Keys that this document does not describe are errors, so a misspelt key is
reported rather than ignored.

## Example

```toml
cols = 3
rows = 2
gap = { outer = 12, inner = 8 }
stack = { offset = 12, depth = 4 }

[displays.external]
match = "DELL U2723QE"
layouts = ["work", "focus"]

[displays.other]
layouts = ["focus"]

[layouts]
work = [
  { x = 0, y = 0, w = 2, h = 2, alias = "main" },  # panel 1
  { x = 2, y = 0, w = 1, h = 1 },                  # panel 2
  { x = 2, y = 1, w = 1, h = 1 },                  # panel 3
]
focus = [
  { x = 0, y = 0, w = 3, h = 2, alias = "main" },  # panel 1
]
```

## Top level

| Key | Type | Default | Meaning |
| --- | --- | --- | --- |
| `cols` | integer, 1 or more | `16` | Columns of the grid |
| `rows` | integer, 1 or more | `8` | Rows of the grid |
| `gravity` | direction | `"down"` | The gravity of every panel that does not set its own |
| `gap` | integer, or table | `0` | Space around and between panels |
| `stack` | table | see below | How windows sharing a panel are offset |
| `navigation` | table | see below | Whether directional navigation may cross displays |
| `displays` | table of displays | see below | Which layouts each display uses, keyed by name |
| `layouts` | table of layouts | required | The layouts, keyed by name |

The grid, the gaps, the gravity and the stack apply to every layout on every
display. A layout only says which panels there are and where they lie on the
grid.

`layouts` holds at least one layout. `displays` may be left out only when
there is exactly one layout; every display then uses it.

Display and layout names, and aliases, are made of ASCII letters, digits,
`-` and `_`, so that they can be typed on a command line unquoted.

### The grid

The grid divides the part of a screen that windows may use — on macOS, the
screen without the menu bar and the Dock — into `cols` equal columns and
`rows` equal rows, after the gaps are taken out.

### `gap`

A table with two integer keys, each 0 or more and 0 when left out:

- `outer` — between the screen's edge and the panels on the edge of the grid.
- `inner` — between two panels side by side.

A single integer sets both. Gaps fall only between panels, never between the
cells inside one panel, so panels of any size line up with the grid. When a
panel borrows another, the gap between them disappears.

### `stack`

A table with two integer keys:

- `offset` (0 or more, default `12`) — how far each window is shifted right
  and down from the window behind it.
- `depth` (1 or more, default `4`) — how many distinct positions the cascade
  has. Windows beyond that many share the last position.

All windows in a panel share one size: the panel's size less one `offset` for
each position after the first that is in use.

Gaps and offsets are in logical pixels — points on macOS — so they look the
same on every display scale.

### `navigation`

A table of independent boolean settings:

| Key | Default | Meaning |
| --- | --- | --- |
| `focus_cross_display` | `true` | `focus <direction>` continues to a neighboring display when there is no focus destination on the current display |
| `move_cross_display` | `false` | `move <direction>` and `swap <direction>` continue to a neighboring display when there is no panel in that direction |

For example, to keep both kinds of navigation on the current display:

```toml
[navigation]
focus_cross_display = false
move_cross_display = false
```

The explicit `focus display` and `move display` commands cross displays
regardless of these settings. A valid file reload applies changes to these
settings without restarting the daemon.

## A display

| Key | Type | Default | Meaning |
| --- | --- | --- | --- |
| `match` | string | none | The name the system gives the display |
| `layouts` | array of layout names | required | The layouts this display switches among |

A display the system reports by the name in `match`, compared exactly, uses
that entry. A display that no entry matches uses the entry without `match`;
if there is none, paneleter leaves that display's windows alone.

`layouts` holds at least one name, each naming a layout in `layouts` at the
top level, with none listed twice. The first is in effect when the daemon
starts or the display appears; switching layouts on a display moves among
its list and never changes the file. When the file is reloaded, a display
keeps the layout in effect if it is still listed for it, and goes back to
the first otherwise. A layout may be listed for several displays, and a
layout listed for none is kept but never used.

No two entries share a `match`, and at most one entry leaves it out.

## A layout

A layout is an array of at least one panel. Panels are numbered from 1 in
the order they are written, and commands refer to a panel by that number or
by its alias.

## A panel

| Key | Type | Default | Meaning |
| --- | --- | --- | --- |
| `x` | integer, 0 or more | required | The leftmost column, counted from 0 |
| `y` | integer, 0 or more | required | The top row, counted from 0 |
| `w` | integer, 1 or more | required | Width in columns |
| `h` | integer, 1 or more | required | Height in rows |
| `alias` | string | none | Another name for the panel |
| `gravity` | direction | the top level's | The direction this panel grows into empty panels |

A panel lies entirely inside the grid. Panels of a layout may overlap, for a
window meant to sit over others; each overlap is reported as a warning. Cells
that no panel covers are left unused.

An alias begins with a letter, so it never reads as a panel number, and no
two panels of a layout share one. Panels of different layouts may share an
alias, so that a command naming it works in each of those layouts.

### Gravity

A direction is one of `"down"`, `"up"`, `"left"`, `"right"` or `"none"`.

An occupied panel grows in its gravity direction over the empty panels next
to it, as long as they cover exactly the columns it spans (for `"down"` and
`"up"`) or the rows it spans (for `"left"` and `"right"`), together forming
a rectangle. It keeps growing past them the same way, and stops at the first
panel that is occupied or does not line up, or at the edge of the grid. A
panel whose gravity is `"none"` never grows.

A layout in which two panels could ever grow over the same empty panel is
rejected, so which panel takes an empty one never depends on anything but
which panels are occupied.
