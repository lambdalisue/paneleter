# Placement rules and snapshots

A rule set describes display layouts and matching windows' destinations.
A snapshot is a rule set captured from the current desktop: it records precise
window selectors, display layouts, stack order, and original free-window frames.
Handwritten and captured rules use the same data model and application process.

The daemon captures the latest rules every two seconds and applies them at
startup by default. A named snapshot or no startup application can be selected.
Capturing and applying named rule sets is also available while the daemon runs.

Applying a rule set acts on windows that already exist. It does not launch
applications, change focus, or switch Spaces. Rules run in file order; the first
matching rule supplies a window's destination. All specified match fields must
match. Unmatched windows retain their assignments. Display layout rules use the
same panel remapping as an interactive layout change.

Precise identity selectors prefer the same application's native window ID and
process. If those are unavailable, an unambiguous application/title match may
identify the window. Ambiguous windows and unavailable destinations are skipped.
The saved original frame lets toggling placement release a recovered window.

## Commands and storage

- `paneleter rules capture NAME` captures a named rule set.
- `paneleter rules apply --snapshot NAME` applies it; `latest` selects autosave.
- `paneleter rules apply` reads and applies the configured rules file.
- `snapshot save NAME` and `snapshot restore NAME` are compatibility commands
  for capturing and applying the same rule sets.
- `daemon --restore latest|none|NAME` selects startup application (default: latest).
- `daemon --snapshot-dir PATH` changes captured-rule storage.
- `daemon --rules PATH` changes the configured rule set (TOML or JSON).
- `daemon --apply-rules` applies configured rules after startup recovery.
- `daemon --autosave-seconds N` changes capture interval (default: 2; 0 disables).

Captured rule sets use versioned JSON in `$XDG_STATE_HOME/paneleter/snapshots`,
or `~/.local/state/paneleter/snapshots` when unset. Named rule sets are separate
from periodically replaced `latest.json`. Writes replace the complete file
atomically. An invalid source is reported and is not silently overwritten at
startup. A missing latest file starts an empty session; an explicitly named
missing file is an error. Names use ASCII letters, digits, `_`, and `-`.
The original version-1 snapshot format is upgraded when read.

## Rule format

Rule sets accept TOML and JSON with the same fields. The configured file defaults
to `rules.toml` beside the layout and hotkey files. For example:

```toml
[[displays]]
name = "DELL U4025QW"
layout = "wide-3x2"

[[rules]]
app = "Slack"
display = "DELL S2725QS"
panel = 2

[[rules]]
bundle_id = "com.apple.Safari"
title_contains = "Documentation"
display = "DELL U4025QW"
panel = 3
```

`app`, `bundle_id`, and `title` match exactly; `title_contains` matches a substring.
`identity` adds a precise window selector containing `app`, optional `bundle_id`,
`pid`, optional native `number`, and `title`. Captured rules use this selector.
At least one match field is required. `display` names the system display and
`panel` is a positive panel number. Unknown fields are errors.

Rules may also carry captured `space`, `raised`, `placed`, and `restore` metadata
for the original Space, stack order, and free frame. Layout and placement remain
rules regardless of whether they were handwritten or captured.
