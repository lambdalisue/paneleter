# Assign display layout families through rules

Status: Accepted; supersedes [Choose layouts per display](20261212-choose-layouts-per-display.md)

## Decision

Display rules are the only place that assigns an ordered family of available
layouts to a display. Rules select by display attributes. Built-in fallback
rules select suitable families by the rotated display's aspect ratio; personal
rules take precedence. The active member is runtime state, recoverable from a
snapshot when still permitted by the family.

## Alternatives considered

- Keep display matching in the layout file as well as in rules. Two sources
  could disagree about the available layouts and matching precedence.
- One family for all displays. Wide, regular, and portrait displays require
  different arrangements.
- Match built-in defaults by physical model or absolute resolution. Defaults
  would depend on hardware inventory or display scaling rather than shape.
- Reapply the first layout whenever a rule is observed. It would discard manual
  selection and snapshot recovery.

## Consequences

- Layout definitions have no display selectors.
- Layout cycling follows the selected family's order on each display.
- Matching a display does not depend on its current window work area.
- Changing a family retains the active layout when it is still available.

## Context

Display matching and layout selection were expressed in both configuration and
placement rules. One rule system can express personal identification as well as
portable defaults without duplicating that responsibility.
