# Expand panels downward to preserve content arrangement

Status: Superseded by [Always expand occupied panels downward](20261214-always-expand-occupied-panels-downward.md)

## Decision

Gravity extends an occupied panel only downward through consecutive empty
panels in its column. Its width and top edge stay fixed. Its assignment and
base area do not change. Gravity can be disabled, but has no configurable
horizontal or upward direction.

## Alternatives considered

- Expand in any configured direction. Horizontal expansion can change text
  wrapping and responsive layouts; upward expansion moves the top controls.
- Use fixed areas only. It preserves geometry but leaves useful space below an
  occupied panel unavailable until the user changes layouts.
- Collapse empty leaves in a split tree. It can move or resize unrelated places
  when one becomes empty.

## Consequences

- Occupancy changes affect the bottom edge within one column.
- Placing a window in borrowed space restores the borrower to the available
  extent above it.
- Column boundaries and panel identities remain stable. Changes to the stack
  or an explicit layout switch have their own resizing behavior.

## Context

Paneleter targets workflows dominated by horizontally written, vertically
scrolling content. W3C's [Understanding Reflow](https://www.w3.org/WAI/WCAG22/Understanding/reflow.html)
explains width-dependent text wrapping and the reading burden of scrolling in
two dimensions. Preserving width avoids one source of content rearrangement;
keeping the top edge fixed preserves the location of upper controls.

Downward expansion is Paneleter's design inference from that context. W3C does
not test automatic window expansion or establish a general cognitive advantage
for vertical resizing. Height-responsive and bottom-anchored applications can
still rearrange content. Gravity names the behavior; it is not its rationale.
