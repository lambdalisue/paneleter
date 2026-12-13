# Placement recovery

The daemon periodically saves the latest display layouts and panel assignments.
Startup restores that snapshot by default. A named snapshot or no restoration
can be selected instead. Saving and restoring named snapshots is also available
while the daemon runs.

Recovery acts on windows that already exist. It does not launch applications,
change focus, or switch Spaces. A window that can no longer be identified
unambiguously is skipped. A missing display, layout, or panel is skipped rather
than silently replaced with a different destination. Windows absent from a
restored display snapshot are released in place. The original free-window
frame is retained so toggling placement after recovery can still release it.

Placement rules can arrange existing windows independently of snapshots. Rules
are evaluated in file order; the first matching rule supplies the destination.
All specified match fields must match. No rule means the window stays as it is.

## Commands and files

- `paneleter snapshot save NAME` saves a named snapshot.
- `paneleter snapshot restore NAME` restores it; `latest` selects the autosave.
- `paneleter rules apply` reads the rules file and arranges existing windows.
- `daemon --restore latest|none|NAME` selects startup recovery (default: latest).
- `daemon --snapshot-dir PATH` changes snapshot storage.
- `daemon --rules PATH` changes the rules file.
- `daemon --apply-rules` applies rules after startup recovery.
- `daemon --autosave-seconds N` changes the save interval (default: 2; 0 disables).

Snapshots are versioned JSON records intended for machine use. They live in
`$XDG_STATE_HOME/paneleter/snapshots`, or
`~/.local/state/paneleter/snapshots` when unset. Named snapshots are separate
from the periodically replaced `latest.json`. Writes replace the complete file
atomically. An invalid snapshot is reported and is not silently overwritten at
startup. A missing latest snapshot starts an empty session; an explicitly named
missing snapshot is an error. Names use ASCII letters, digits, `_`, and `-`.

Rules default to `rules.toml` beside the layout and hotkey files. For example:

```toml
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
At least one match field is required. `display` is the system display name and
`panel` is a positive panel number in its current layout. Unknown fields are
errors, so a misspelled match cannot unexpectedly arrange unrelated windows.
