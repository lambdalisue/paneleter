# Always expand occupied panels downward

Status: Accepted; supersedes [Expand panels downward to preserve content arrangement](20261212-expand-panels-downward-to-preserve-content-arrangement.md)

## Context

Downward expansion is what sets paneleter apart from other window managers: a
window alone at the top of a column uses the empty space below it while keeping
its width and top edge. Without it, paneleter is a grid of fixed places that
other window managers already provide. Layouts also rely on it: a tall panel
beside short ones is drawn by leaving the panels below it empty.

## Decision

An occupied panel always extends downward through consecutive empty panels in
its column. Its width and top edge stay fixed, and its assignment and base area
do not change. Expansion has no setting to turn it off or point it elsewhere.

## Alternatives considered

- Keep a setting that disables expansion. It serves people who would be better
  served by another window manager, and makes every layout mean two things.
- Expand in any configured direction. Horizontal expansion can change text
  wrapping and responsive layouts; upward expansion moves the top controls.

## Consequences

- A layout means one thing: its panels and how they grow are fixed by it.
- A panel's visible area can be read from occupancy alone.
- Layout files that set `gravity` no longer load.
