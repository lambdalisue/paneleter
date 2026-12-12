# paneleter

A window manager that places windows into panels drawn on a screen grid.

> [!NOTE]
> paneleter is at an early design stage. Nothing below works yet; it shows
> what the project aims for.

Divide the screen into a grid, name rectangles of cells as panels, and send
windows to them:

```toml
[layouts.default]
cols = 3
rows = 2
gravity = "down"
gap = { outer = 12, inner = 8 }
stack_offset = 12

[layouts.default.panels]
main  = { x = 0, y = 0, w = 2, h = 2 }
upper = { x = 2, y = 0, w = 1, h = 1 }
lower = { x = 2, y = 1, w = 1, h = 1 }
```

```sh
paneleter place upper   # the window fills upper and lower: lower is empty
paneleter place lower   # the first window shrinks back to upper
paneleter place lower   # a third window cascades over the second in lower
```

An empty panel is borrowed by the occupied panel above it (its gravity is
down), windows sharing a panel are offset so each one shows, and saving the
file applies the new layout at once.

## Install

Not released yet.

## Usage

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
