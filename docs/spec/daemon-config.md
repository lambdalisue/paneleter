# Daemon configuration

The daemon reads `config.toml` from `$XDG_CONFIG_HOME/paneleter`, or
`~/.config/paneleter` when unset. A missing default file uses the defaults.
An explicitly selected `--config PATH` must exist and be valid.

```toml
activation_key = "alt"
indicators = true
restore = "latest"
autosave_seconds = 2
apply_rules = false

# Optional file paths:
# layouts = "layouts.toml"
# hotkeys = "hotkeys.toml"
# rules = "rules.toml"
# snapshot_dir = "saved"
```

File paths are nonempty strings. Paths written in the file are relative to its
parent directory; there is no shell, variable substitution, or tilde expansion.
Omitted layout, hotkey, and rule paths use the standard filenames beside the
configuration file. Omitted snapshot storage uses the state directory described
in [placement recovery](recovery.md).

`activation_key` names one logical modifier or several joined by `-`, written as
the modifiers of a hotkey: `alt`, `ctrl`, `shift` and `super`, with `opt` and
`cmd` as their Mac names. `alt-cmd` makes Alt and Command together the
activation key. Shift alone is rejected, as is a modifier named twice. Both
physical sides of a modifier count as that modifier. Its held state controls panel discovery and
drag placement independently of whether a hotkey file exists. Bindings refer
to it as `mod`; see [panel interaction](interaction.md). Invalid resolved
bindings or collisions are configuration errors.

An optional `borders` table enables or disables placement borders and controls
focused and unfocused colors and widths,
contrast edges, opacity, offset, and corner geometry. Its format and defaults
are defined in [placement indicators](placement-indicators.md). It affects
placement borders, independently of activation-key panel discovery. An
optional `overlay` table sets the colors of activation-key panel discovery; see
[panel interaction](interaction.md).

`indicators` and `apply_rules` are booleans. `restore` is `latest`, `none`, or a
valid snapshot name. `autosave_seconds` is an integer from 0 to 86400; zero
disables periodic saving. Defaults are shown above. Unknown settings and invalid
values are errors.

Command-line options override file values, including explicit false and zero.
Command-line paths are relative to the working directory. `--indicators` and
`--no-indicators` control placement outlines; `--apply-rules` and
`--no-apply-rules` control handwritten rules at startup.

The daemon watches `config.toml` and applies it each time it is saved: the
activation key, indicators, borders, overlay colors and autosave interval take
effect at once. `restore` and `apply_rules` describe what happens when the
daemon starts, so they are read again but act only at the next start, and so
does a changed file path. A saved file that is invalid, or an activation key
that makes resolved hotkey bindings collide, is reported and the settings in
effect stay. Command-line options keep overriding the file after a reload.

Layouts and hotkeys reload when their files change. Rule files reload
display-family policies when saved. Explicit layout-selection and window actions
run only when requested; `apply_rules` controls those startup actions, not
automatic display-family selection.

## Setup and checking

`config init [--config PATH]` creates a starter configuration, layout, hotkeys,
and an empty personal rule file. Existing files are preserved. Starter settings
use the built-in catalog and aspect-ratio fallback policies described in
[display policies](display-policies.md), without naming specific hardware.
Recommended bindings use `mod`, so changing the activation key changes their
common modifier.

`config check [--config PATH]` validates settings, layouts, hotkeys, available
rules, and the selected startup snapshot without changing files or moving
windows. A missing latest snapshot, an optional missing hotkey file, and a missing default
personal rule file are allowed. An explicitly selected missing rule file is an error. A missing hotkey file permits CLI-only operation;
an invalid existing hotkey file is still an error.
A missing named snapshot is an error. Validation does not prove that a rule will
match a currently connected display or window.

`doctor [--config PATH]` performs those checks, reports the effective paths,
indicator setting, daemon responsiveness, and the calling process's
Accessibility permission. `--request-permissions` explicitly requests the
system's permission prompt. Only a person can grant it.
