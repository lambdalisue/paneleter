# Choose layouts per display

Status: Superseded by [Assign display layout families through rules](20261212-assign-display-layout-families-through-rules.md)

## Context

A large external display and a laptop's built-in display call for different
layouts: a grid that suits one is cramped or wasteful on the other. One set
of layouts for every display forces the user to switch layouts by hand
whenever a display is connected or removed.

## Decision

The configuration assigns layouts to displays. Each display is matched by
its name to an entry that lists the layouts it may use, and the display
switches only among those. Layouts are defined once and may be listed for
several displays.

## Alternatives considered

- One set of layouts for every display. It is simpler, but the layout in
  effect would be wrong on every display it was not drawn for.
- Define layouts inside each display's entry. Each entry reads on its own,
  but a layout wanted on two displays has to be written twice.
- Match displays by size or resolution. It generalises, but two displays of
  similar size are hard to tell apart, and the rule for which entry wins
  becomes hard to predict.

## Consequences

- Connecting or removing a display applies that display's layouts without
  the user doing anything.
- Each display has a layout in effect of its own, and switching layouts acts
  on one display.
- Two entries that would match the same display are a configuration error.
