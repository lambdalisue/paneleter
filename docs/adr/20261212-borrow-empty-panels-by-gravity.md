# Borrow empty panels by gravity

Status: Superseded by [Expand panels downward to preserve content arrangement](20261212-expand-panels-downward-to-preserve-content-arrangement.md)

## Context

Panels are fixed rectangles on a grid, yet a window alone in a column should
not leave the space under it unused. When an empty panel lies next to several
occupied ones, something has to decide which of them takes it, and the result
must stay a rectangle.

## Decision

Each panel has a gravity direction, downward unless the configuration says
otherwise. An occupied panel extends in its gravity direction over empty
panels that cover exactly its span, and stops at the first panel that is
occupied or does not line up. A panel never grows in any other direction.

## Alternatives considered

- Let any adjacent occupied panel take an empty one. Two panels can claim the
  same space, and a tie-break rule would make the result hard to predict.
- Define panels as a split tree whose empty leaves collapse. It removes the
  ambiguity, but a tree cannot express every arrangement drawn on a grid.
- List explicitly which panels each panel may borrow. Precise, but verbose for
  the common case that one default direction covers.

## Consequences

- Every occupied panel's area is a rectangle, and which panel takes an empty
  one never depends on the order windows arrived.
- An empty panel with no occupied panel pointing at it stays empty.
- Whether a configuration can produce non-rectangular areas is decidable when
  it is loaded.
