# Order placement overlays through the window server

Status: Superseded by [Give placement outlines independent window-server surfaces](20261213-isolate-placement-outline-ordering.md)

## Decision

Use dynamically resolved window-server functions to order paneleter's own
placement overlays relative to their target windows and to read native corner
radii. These calls never change another application's windows or Spaces.
Keep the AppKit ordering and a conventional corner radius as fallbacks.

## Alternatives considered

- Use AppKit ordering alone. Its application ordering can hide an inactive
  window's outline.
- Keep all outlines above all applications. An outline could then show over
  an unrelated window that covers its target.

## Consequences

- Nonfocused placement indicators can follow their targets' stacking order
  without raising the targets or changing focus.
- Native corner radii can differ between applications.
- A macOS update may remove these functions. Missing functions fall back
  independently, so they do not prevent the daemon from starting.

## Context

Placement indicators must distinguish managed windows even when they are
not focused. Their outlines must follow the target's contour and remain
behind any window covering it. AppKit ordering alone did not provide this
behaviour consistently across applications.
