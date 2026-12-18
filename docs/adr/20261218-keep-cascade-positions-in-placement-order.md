# Keep cascade positions in placement order

Status: Accepted; supersedes [Stack windows in a panel as a cascade](20261212-stack-windows-in-a-panel-as-a-cascade.md)

## Context

Windows in one panel overlap as a cascade, each offset from the one before so
that every window shows an edge. The offsets followed the stacking order, so
bringing a window to the front moved every window of the stack. Each switch
waited on the application to move each window, and stepping through a stack
felt slow.

Raising a window without moving it still leaves every window an edge: the
offsets run in one direction, so the windows placed before the front one show
on one side of it and those placed after it show on the other.

## Decision

Windows in one panel share a single size and overlap as a cascade whose
positions follow the order they were placed in. Bringing a window to the front
only raises it.

## Alternatives considered

- Reorder the cascade by stacking order, so the front window always takes the
  same position. Every switch moves every window of the stack.
- Split the panel among its windows. It duplicates what tiling window managers
  do and makes small panels unusable.
- Overlap the windows exactly. Nothing shows that other windows are there.

## Consequences

- Each added window shrinks the shared size by one offset, so the number of
  offset steps needs a limit.
- Changing the front window moves no window.
- The front window is not always in the same position; it is told apart by
  being on top.
- Placing a window again puts it at the last position.
