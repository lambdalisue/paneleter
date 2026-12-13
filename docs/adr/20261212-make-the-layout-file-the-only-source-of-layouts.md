# Make the layout file the only source of layouts

Status: Superseded by [Keep layout definitions separate from selection](20261212-keep-layout-definitions-separate-from-selection.md)

## Context

Layouts should change live: edited, switched, eventually drawn on screen.
Edits that live only at run time would leave the running layouts matching
nothing the user can read or keep. Switching is different: it happens many
times a day and only picks one of the layouts the file already holds, and
writing the file on every switch would churn a file the user edits by hand.

## Decision

What the layouts are comes only from the layout file. paneleter watches the
file and applies it when it changes, and every way of editing a layout writes
the file. A file that fails validation is reported and leaves the last valid
layouts in effect.

Which layout is in effect is state of the running daemon. Switching layouts
changes that state and never writes the file.

## Alternatives considered

- Commands that change gaps or panels at run time without touching the file.
  The applied layouts would drift from the file and be lost on restart.
- Record the layout in effect in the file. A restart would keep it, but
  every switch would rewrite a file the user edits.

## Consequences

- Live editing is file editing; a visual editor is a writer of the file.
- Saving a half-edited file never scatters the windows.
- A restart puts the first layout back in effect.
