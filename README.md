# paneleter

A window manager that places windows into panels drawn on a screen grid.

> [!NOTE]
> paneleter is under active development. The daemon currently runs on macOS
> and requires Accessibility permission.

Divide the screen into a grid, mark rectangles of cells as numbered panels,
and send windows to them:

```toml
cols = 3
rows = 2
gap = { outer = 20, inner = 16 }

[layouts]
default = [
  { x = 0, y = 0, w = 2, h = 2, alias = "main" },  # panel 1
  { x = 2, y = 0, w = 1, h = 1 },                  # panel 2
  { x = 2, y = 1, w = 1, h = 1 },                  # panel 3
]
```

```sh
paneleter place 2   # the window fills panels 2 and 3: panel 3 is empty
paneleter place 3   # the first window shrinks back to panel 2
paneleter place 3   # a third window cascades over the second in panel 3
```

An empty panel is borrowed by the occupied panel above it (its gravity is
down), windows sharing a panel are offset so each one shows, and saving the
file applies the new layout at once.

## Install

Not released yet.

## Usage

The daemon restores the latest saved layouts and placements by default and
updates the snapshot every two seconds. Recovery does not launch applications.

```sh
paneleter daemon                        # restore latest
paneleter daemon --restore none         # start without recovery
paneleter snapshot save work            # save the current arrangement
paneleter snapshot restore work         # restore existing windows
paneleter daemon --restore work         # use a named snapshot at startup
paneleter rules apply                   # arrange windows matching rules.toml
```

See [placement recovery](docs/spec/recovery.md) for matching rules, storage,
and startup options. Snapshot JSON and handwritten TOML files share the rule evaluator.

## Development

Enter the development shell with `nix develop` (or copy `.envrc.sample` to
`.envrc` and `direnv allow`), then:

```sh
just fmt   # format every source
just ci    # everything CI runs: format check, lint, tests
```

The design lives in [docs/concept.md](docs/concept.md), the decisions behind it
in [docs/adr/](docs/adr/), and the behaviour it promises in
[docs/spec/](docs/spec/).

## License

MIT. See [LICENSE](LICENSE).
