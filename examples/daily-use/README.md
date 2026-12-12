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

Alt is Option on macOS. Alt + hjkl focuses adjacent occupied panels;
Ctrl + Alt + hjkl moves a placed window to an adjacent panel. Arrow keys
with the same modifiers navigate between displays.

Ctrl + Alt + Home, PageUp, Delete, End and PageDown place the focused window
in the corresponding panel of the 3x2 navigation-key arrangement. In 2x2,
PageUp and PageDown address the right column; Home and End do nothing.
Delete means forward delete, not Backspace.

## Operations not supported by the current binary

The requested Insert bindings, direct focus of a numbered panel, and
Ctrl + Alt + Space to cycle layouts require application changes. They are
omitted from `hotkeys.toml` so that it remains loadable by the current
binary.

Until layout cycling is available, select a layout explicitly on the
focused window's display:

```sh
paneleter layout use wide-3x2
paneleter layout use wide-3x2-center
paneleter layout use wide-2x2
paneleter layout use portrait-1x3
paneleter layout use portrait-1x2
```
