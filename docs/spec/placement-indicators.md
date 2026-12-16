# Placement indicators

On macOS, placement indicators are enabled by default. Set `indicators = false`
in [daemon configuration](daemon-config.md), or pass `--no-indicators`, to
disable them. `--indicators` enables them for a particular run.

With default styling, windows assigned to panels have an opaque colored outline
with a dark contrast edge that follows native rounded corners. Focused windows
use a stronger blue outline; other placed windows use orange. Border settings
can change that appearance or disable borders independently.
An unplaced window has no outline, even when its frame happens to match a
panel. Outlines do not take keyboard focus or intercept mouse input.

Outlines indicate that a window is at its assigned panel position. They disappear
while it is being moved or presented away from that position, including in
Mission Control, and return when it is back in place. They also disappear when
a window is released, closed, minimized, hidden, or on a Space that is not being shown.
They follow the window's stacking order, so a window in front also covers
the outlines of windows behind it.

A placement command briefly displays the destination panel number. Releasing
a window briefly confirms its release. A focus command that finds no window
to focus briefly says so. These messages do not take focus or
block input, and disappear without any action from the user.

## Border settings

`config.toml` accepts an optional `borders` table. Omitted values use the defaults
shown here. Settings take effect when `config.toml` is saved; layout-file reloads do not
change border styling.

```toml
[borders]
enabled = true
focused_color = "#00A6FF"
unfocused_color = "#FF9E14"
focused_width = 6.0
unfocused_width = 4.0
contrast_color = "#080D14"
contrast_width = 1.0
opacity = 1.0
offset = 0.0
corner_radius = "auto"
```

| Field             | Type and range                    | Meaning                                                       |
| ----------------- | --------------------------------- | ------------------------------------------------------------- |
| `enabled`         | Boolean                           | Enable or disable the entire placement-border feature         |
| `focused_color`   | Hex color                         | Main stroke for the focused placed window                     |
| `unfocused_color` | Hex color                         | Main stroke for other placed windows                          |
| `focused_width`   | Number, 0 through 64              | Focused stroke width                                          |
| `unfocused_width` | Number, 0 through 64              | Unfocused stroke width                                        |
| `contrast_color`  | Hex color                         | Backing stroke around the main stroke                         |
| `contrast_width`  | Number, 0 through 16              | Additional contrast thickness on each side of the main stroke |
| `opacity`         | Number, 0 through 1               | Multiplier for both stroke colors' alpha                      |
| `offset`          | Number, 0 through 64              | Distance from the window edge to the main stroke's inner edge |
| `corner_radius`   | `"auto"` or number, 0 through 256 | Window-edge corner radius to follow                           |

Colors are `#RRGGBB` or `#RRGGBBAA`, with case-insensitive hexadecimal digits.
Six-digit colors are opaque. Eight-digit colors provide per-color alpha,
multiplied by `opacity`. Numeric values must be finite. Unknown fields, malformed
colors, or out-of-range values reject the configuration before drawing.

Set `[borders] enabled = false` to disable the entire border feature, including
border creation, drawing, and periodic ordering updates. Placement feedback,
keyboard commands, drag placement, and activation-key panel discovery are
independent and remain available. All border settings are still validated when
disabled so enabling them later does not expose an invalid configuration.

Widths, offsets, and radii use logical display units, including fractional
values. A zero width hides the corresponding focus state's border; zero
`opacity` hides both. Zero `contrast_width` disables the backing stroke.
`indicators = false` or `--no-indicators` disables all placement indicators
regardless of these settings.

`"auto"` follows each native window's rounded corners, using a radius of 9 when
native geometry is unavailable. A numeric radius overrides that window-edge
radius and is clamped to half the window's shorter side. Stroke radii and
backing surfaces account for width and offset, so thick borders are not clipped
and rounded outlines stay aligned. Styling never changes a window's size,
assignment, or stacking order.

Layout gaps are separate from border thickness. Wider strokes or offsets may
need larger gaps to remain visually distinct; border settings do not silently
increase those gaps. The activation-key panel overlay is independent of these
placement-border settings.
