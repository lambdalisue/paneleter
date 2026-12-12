# Daily-use configuration

These files target a DELL U4025QW in landscape orientation and a DELL
S2725QS in portrait orientation. Other displays are left unmanaged.

The wide display lists equal 3x2, 3x2 with 1:2:1 column widths, and equal
2x2 layouts, in that order. The portrait display lists equal 1x3 and 1x2
layouts. Panel numbers run left to right, then top to bottom. The first
layout in each display's list is selected on daemon startup.

The files use the standard downward gravity: an occupied panel expands
into empty panels below it. Set `gravity = "none"` at the top level of
`layouts.toml` if every window should keep its panel's original height.

Run from the repository root:

```sh
nix develop -c cargo run -p paneleter -- daemon \
  --layouts "$PWD/examples/daily-use/layouts.toml" \
  --hotkeys "$PWD/examples/daily-use/hotkeys.toml"
```

The daemon requires macOS Accessibility permission. It watches both files,
so saving a valid edit applies it without restarting. Windows stay where
they are until explicitly placed in a panel. For example:

```sh
paneleter place 1
```

Directional focus crosses to a neighboring display when there is no local
destination. Window movement stays on its display. Change
`navigation.focus_cross_display` and `navigation.move_cross_display` in
`layouts.toml` independently to select these behaviors.

Alt is Option on macOS. Alt + hjkl focuses adjacent occupied panels;
Ctrl + Alt + hjkl moves a window to an adjacent panel. An unplaced window
uses the panel at its center as its starting panel. Ctrl + Alt + Return
(Enter) places a free window in the panel at its center; on a placed
window it restores the original position and size and releases the panel. Arrow keys
with the same modifiers navigate between displays.

Shift + Alt + hjkl swaps the focused window with the front window in the
neighboring panel. An empty panel acts like a move. This follows
`navigation.move_cross_display`, so swaps stay on the current display by
default.

Alt + n and Alt + p cycle forward and backward through windows in the
current panel, in placement order, wrapping at either end.

Ctrl + Alt + Space cycles layouts on the focused window's display, in the
order listed above.

Alt + Insert, Home, PageUp, Delete, End and PageDown focus panels 1 through
6 of either 3x2 layout. Ctrl + Alt with those keys places the focused window
in the corresponding panel. In 2x2, Insert and PageUp address the top row,
and Delete and PageDown address the bottom row; Home and End do nothing.
Delete means forward delete, not Backspace. Insert uses the Help key on a
Mac keyboard, or Insert on an external keyboard that sends that key code.

Direct panel focus leaves the focus unchanged when the panel is empty.
The portrait layouts use hjkl for panel navigation and the arrow keys for
display navigation; the six direct panel keys are only assigned in the
landscape layouts.

To use the standard configuration paths, copy `layouts.toml` and
`hotkeys.toml` into `~/.config/paneleter/` (or `$XDG_CONFIG_HOME/paneleter/`)
and run:

```sh
nix develop -c cargo run -p paneleter -- daemon
```
