# Keep layout definitions separate from selection

Status: Accepted; supersedes [Make the layout file the only source of layouts](20261212-make-the-layout-file-the-only-source-of-layouts.md)

## Decision

User-defined layouts come only from the layout file. Built-in presets form a
read-only catalog alongside them. Every user editing interface writes the same
file. Neither display rules nor snapshots contain layout geometry.

The selected layout is runtime state. Switching or restoring it never rewrites
layout definitions. Invalid edits leave the last valid definitions in effect.

## Alternatives considered

- Embed geometry in display rules or snapshots. The same named layout could
  acquire multiple conflicting definitions.
- Keep runtime-only edits. Applied geometry would drift from the definitions
  the user can read and retain.
- Store the current selection in the layout file. Frequent switches would
  rewrite user configuration even though no definition changed.

## Consequences

- Named built-in and custom definitions are resolved through one catalog.
- A visual editor writes custom definitions rather than changing daemon-only
  geometry.
- Snapshot recovery can preserve a selection while recomputing frames for the
  current display work area.

## Context

Layout geometry, display policy, and current selection change for different
reasons. Giving them separate owners allows defaults, live editing, and recovery
to coexist without competing sources of geometry.
