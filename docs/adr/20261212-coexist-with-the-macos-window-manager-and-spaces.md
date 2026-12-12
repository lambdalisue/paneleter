# Coexist with the macOS window manager and Spaces

Status: Accepted

## Context

On macOS the system keeps full control of Spaces, Mission Control and native
full screen. Window managers that take over these features either need System
Integrity Protection turned off, or emulate workspaces by hiding windows off
screen, which confuses Mission Control and the Dock. A window manager that
also undoes what the user does by hand fights the user as well as the system.

## Decision

paneleter works within what macOS offers to an ordinary application with the
Accessibility permission, and leaves to the system whatever the system owns:

- It never requires System Integrity Protection to be turned off.
- It does not emulate workspaces or move windows off screen; Spaces stay the
  workspaces. Panel occupancy is kept per Space.
- It does not manage windows in native full screen.
- When the user moves or resizes a managed window by hand, paneleter releases
  that window from its panel instead of putting it back.

## Alternatives considered

- Control Spaces through private APIs with System Integrity Protection off,
  as yabai does. Many users cannot or will not turn it off.
- Emulate workspaces of its own, as AeroSpace does. It replaces Spaces rather
  than coexisting with them.
- Snap a moved window back to its panel. The user loses a fight with the tool
  they configured.

## Consequences

- paneleter cannot move windows between Spaces; the user does that with the
  system, and the window joins the panels of the Space it lands in.
- A layout applies to the Space being shown, and each Space fills its panels
  independently.
- paneleter must tell its own frame changes apart from the user's, so that it
  does not release a window it has just moved.
