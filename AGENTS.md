# paneleter

A window manager that places windows into panels drawn on a screen grid.

## How it is built

- **Test first.** Red → green → refactor. Write the failing test before the
  code that makes it pass.
- **Each layer holds one thing.** Put a fact in the one layer that owns it,
  and nowhere else.

  | Layer | Holds |
  | --- | --- |
  | `docs/concept.md` | what this is and for whom |
  | `docs/adr/` | one decision and why it was made |
  | `docs/spec/` | the behaviour users and other components can rely on |
  | Tests | the details that pin the behaviour down: rules, boundaries, tables |
  | Code | how it is done |
  | Commits | why a change was made |
  | Comments | why it is not done another way |

  Before writing, fixing or reviewing a record, read `docs/adr/README.md`;
  before writing, fixing or reviewing a spec, read `docs/spec/README.md`.
  Follow their writing order.
- **Layout logic stays pure.** `paneleter-core` never calls a window system.
  It turns events into commands; platform crates only report events and carry
  out commands. A behaviour that can be tested in core is tested there.
- **Dependencies are current.** Before adding or bumping one, look up its
  latest release in the registry. Do not copy a version from memory or from
  another repository.

## Quality gate

Run `just ci` before reporting a change as done. CI runs the same recipe.

## Layout

| Path | What lives there |
| --- | --- |
| `crates/core/` | `paneleter-core`: configuration, layout computation, window state; platform-independent and pure |
| `crates/cli/` | `paneleter`: the binary (daemon and CLI) |
| `crates/macos/` | `paneleter-macos`: windows, displays and their changes through Accessibility; only its pure parts build on other systems |
| `crates/settings/` | `paneleter-settings`: the settings window, and the edits it makes to the files; only the file edits build on other systems |
| `docs/` | concept, ADRs, specs, references |
| `scripts/` | release helpers that `just ci` also runs |
| `assets/` | drawings shipped with the apps, and what is rendered from them |

Platform crates join as `crates/<os>/` (`paneleter-macos`, …) when they are
written.

## Language

- README, docs and commit messages: English
- Code comments, log and error messages: English

## Commits

Scoped Commits:

```
<scope>: <description>

<why this change is needed>
```

- The scope names where the change is, from the table below. Several scopes
  are joined with `, `; a change across the whole tree uses `treewide`.
- The description starts in lower case, has no trailing period, and stays
  within 72 characters.
- The body explains why. The code shows how; the tests show what.
- A release commit is `release: vX.Y.Z`.
- A breaking change says so in the body and carries a `BREAKING CHANGE:`
  trailer.

| Scope | Covers |
| --- | --- |
| `core` | `crates/core/` |
| `cli` | `crates/cli/` |
| `macos` | `crates/macos/` |
| `settings` | `crates/settings/` |
| `docs` | `docs/concept.md`, `README.md`, `AGENTS.md` |
| `adr` | `docs/adr/` |
| `spec` | `docs/spec/` |
| `ci` | `.github/` |
| `nix` | `flake.nix`, `flake.lock` |
| `assets` | `assets/` |
| `deps` | dependency updates |
| `config` | example configurations in `examples/` |

Add a row when a new area appears.
