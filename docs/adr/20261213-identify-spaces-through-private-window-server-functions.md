# Identify Spaces through private window server functions

Status: Accepted

## Context

paneleter keeps panel occupancy per Space. macOS has no public way to learn
which Space a display shows or which Space a window is on: the Accessibility
API lists windows but says nothing of their Spaces.

## Decision

On macOS, paneleter reads which Space each display shows and which Space each
window is on through private functions of the window server. It uses only
functions that need neither System Integrity Protection turned off nor any
permission beyond Accessibility, and it only reads through them; it never
moves windows or switches Spaces with them.

## Alternatives considered

- Treat each display as showing a single Space. Windows on different Spaces
  of one display would share its panels.
- Guess the Space from which windows become visible. A switch of Space looks
  the same as windows opening and closing, so the guess goes wrong.

## Consequences

- A macOS update may change or remove these functions. paneleter looks them
  up when it runs, and without them falls back to one Space per display
  instead of failing.
- Spaces remain the system's: paneleter follows them and never changes them.
