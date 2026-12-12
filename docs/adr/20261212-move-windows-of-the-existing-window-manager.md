# Move windows of the existing window manager

Status: Accepted

## Context

macOS and Windows do not allow their window manager to be replaced. On
Linux under Wayland only the compositor may move windows, so an outside
program can only ask a compositor that offers a way to do it.

## Decision

paneleter runs alongside the system's window manager or compositor and moves
its windows through the means that system offers. It never takes the place of
the window manager or compositor.

## Alternatives considered

- Write a Wayland compositor for Linux. It would be a separate project of a
  different size, and it would still not help macOS or Windows.

## Consequences

- On Linux, paneleter supports X11 window managers and the Wayland
  compositors that expose an interface for moving windows, one adapter each.
- Anything the host refuses, such as a minimum window size or a native full
  screen, limits what paneleter can do, and the core must tolerate a frame
  that differs from the one it asked for.
