# Give placement outlines independent window-server surfaces

Status: Accepted; supersedes [Order placement overlays through the window server](20261213-order-placement-overlays-with-window-server.md)

## Decision

Give each placement outline an independent window-server surface and order it
immediately behind its target. Keep transient feedback in AppKit windows.
Native decoration metadata continues to determine the outline's contour.

## Alternatives considered

- Keep placement outlines in AppKit panels. Application grouping can raise
  several outlines together, exposing a rear window's outline over a front one.
- Clip each outline against other windows. This duplicates the window server's
  occlusion handling and requires maintaining another representation of stacking.

## Consequences

- Raising a target also updates its outline's relative ordering, without raising
  other outlines or changing keyboard focus.
- Only outline surfaces follow their targets into an existing Space. Application
  windows and their Space assignments are not changed by indicator rendering.
- Unavailable native drawing functions disable outlines; window management and
  transient feedback remain available.

## Context

Stacked windows exposed rear outlines through the foreground window's rounded
corners. Ordering AppKit panels relative to targets did not consistently preserve
individual pairs across applications.
