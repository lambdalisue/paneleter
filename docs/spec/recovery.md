# Placement recovery

A snapshot records the current display layouts, panel assignments, stack order,
and original free-window frames. It is a machine-generated collection of precise
placement rules. Snapshot files and handwritten rule files remain separate;
both are converted into the common rule model defined in
[placement rules](rules.md) and use the same application process.

The daemon periodically saves the latest snapshot and applies it at startup by
default. A named snapshot or no startup recovery can be selected instead.
Saving and applying named snapshots is also available while the daemon runs.

Recovery acts on windows that already exist. It does not launch applications,
change focus, or switch Spaces. Unavailable or ambiguous targets are skipped.
A window that has moved to another Space since capture is skipped. Existing
windows not yet exposed by the platform retain their saved records and recover
when discovered. Autosave preserves these pending records while the windows
still exist; it does not treat delayed discovery as closure. Late recovery does
not reapply saved display layouts.

Unmatched windows retain their assignments, subject to the normal effects of
layout changes, gravity, and stacking described by the rule specification.
The saved original frame lets toggling placement release a recovered window.

Capture selects displays by their platform identifier when available, or by
exact name otherwise, and requires a unique match. Window conditions use the
application identifier (or name when unavailable), process ID, and native window
ID. A title condition replaces the window ID only when that ID is unavailable.
Each captured window rule requires a unique match. Restarting an application
does not implicitly relax those conditions to match a different process.
Recording other metadata does not make it a matching condition.

Older snapshot records are read compatibly and normalized on the next save.
Snapshot JSON has its own schema version, independent of handwritten TOML.

## Commands and files

- `paneleter snapshot save NAME` saves a named snapshot.
- `paneleter snapshot restore NAME` applies it; `latest` selects the autosave.
- `paneleter rules apply` reads and applies the configured handwritten rules.
- `daemon --restore latest|none|NAME` selects startup recovery (default: latest).
- `daemon --snapshot-dir PATH` changes snapshot storage.
- `daemon --rules PATH` changes the handwritten rule file.
- `daemon --apply-rules` applies handwritten rules after startup recovery.
- `daemon --autosave-seconds N` changes the save interval (default: 2; 0 disables).

When both sources are requested at startup, the snapshot is applied first and
the handwritten rules second. An explicitly selected later source can override
a placement made by an earlier source. Each source is a separate application;
the second observes the result of the first. Applying a source does not edit
that source file.

Snapshots are versioned JSON records intended for machine use. They live in
`$XDG_STATE_HOME/paneleter/snapshots`, or
`~/.local/state/paneleter/snapshots` when unset. Named snapshots are separate
from the periodically replaced `latest.json`. Writes replace the complete file
atomically. An invalid snapshot is reported and is not silently overwritten at
startup. A missing latest file starts an empty session; an explicitly named
missing file is an error. Names use ASCII letters, digits, `_`, and `-`.

Handwritten rules default to `rules.toml` beside the layout and hotkey files.
Their format is defined in [placement rules](rules.md). No additional rule
capture command or snapshot-specific rule-application command is required.
