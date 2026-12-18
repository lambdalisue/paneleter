# Stack windows in a panel as a cascade

Status: Superseded by [Keep cascade positions in placement order](20261218-keep-cascade-positions-in-placement-order.md)

## Context

A panel can receive more than one window. Splitting the panel among them
would turn paneleter into a tiler inside every panel; overlapping them
exactly hides that more than one window is there.

## Decision

Windows in one panel share a single size and overlap, each offset slightly
from the one behind it, so that every window shows an edge. Their offsets
follow their stacking order: bringing a window to the front reorders the
cascade.

## Alternatives considered

- Split the panel among its windows. It duplicates what tiling window
  managers do and makes small panels unusable.
- Overlap the windows exactly. Nothing shows that other windows are there.
- Keep offsets fixed and only raise windows. The front window then covers the
  edges that are meant to show the windows behind it.

## Consequences

- Each added window shrinks the shared size by one offset, so the number of
  offset steps needs a limit.
- Changing the front window moves windows but never resizes them.
- paneleter has to follow focus changes the user makes directly, to keep the
  cascade in step with the stacking order.
