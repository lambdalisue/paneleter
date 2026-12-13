# Daily-use configuration

These files use the standard layout catalog and aspect-ratio display policies.
Wide displays receive three columns with two panels per column, equal or with a
wider center column. Regular displays receive two columns with two panels per
column, equal or with a wider left or right column. Portrait displays receive
one column with three panels. See [display policies](../../docs/spec/display-policies.md)
for names, ratios, and classification boundaries.

`layouts.toml` sets gaps, cascade presentation, downward gravity, and independent
cross-display navigation preferences. It contains no display selectors or
custom geometry. `rules.toml` demonstrates a personal policy for a named display
and an optional existing-window placement; other displays retain standard
fallback policies. An empty personal rule file is sufficient for automatic
classification.

Copy the three TOML files beside `config.toml` in the standard configuration
directory. Existing personal files should be edited deliberately rather than
replaced. The activation key is configured in `config.toml`:

```toml
activation_key = "alt"
```

With these bindings, `mod` means Alt (Option on macOS):

- `mod` held: reveal base panel areas and numbers; a native window drop while
  held places the window in the panel under the pointer.
- `mod` + hjkl: focus; Ctrl + `mod` + hjkl: move; Shift + `mod` + hjkl: swap.
- `mod` + arrows: focus another display; Ctrl + `mod` + arrows: move there.
- `mod` + n/p: cycle windows within the panel.
- Ctrl + `mod` + Return: place at the window center, or release to the original
  free frame if already placed.
- Ctrl + `mod` + Space: cycle the display's available layouts.
- `mod` + 1 through 6: focus that numbered panel; add Ctrl to place there.
  A panel number absent from the current layout does nothing.

Directional focus crosses displays by default; directional movement and swaps
stay on their display. Explicit display commands and drag destinations are
independent of those preferences. Panel discovery shows base destinations even
when an occupied panel is expanded downward through an empty one.

```sh
paneleter daemon
paneleter rules apply
paneleter snapshot save work
```

The daemon restores the latest snapshot by default. Display-family policies are
always active; `rules apply` explicitly applies selection and window actions.
Saving layout, policy, or hotkey edits reloads their respective configuration.
