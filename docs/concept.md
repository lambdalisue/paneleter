# Concept

This document describes what paneleter is for and the ideas every design
decision rests on. It is rewritten in place as the concept evolves; decisions
built on it are recorded as ADRs.

## What it is

paneleter is a window manager that places windows into **panels**. The user
divides the screen into one grid (16 columns by 8 rows unless configured),
and a layout marks rectangles of its cells as panels, numbered in order and
optionally given an alias. A global hotkey or a CLI command sends the
focused window to a panel; paneleter moves and resizes it there. paneleter
binds the hotkeys a file of their own defines, kept apart from the layouts,
and every action they trigger is also a CLI command, so a user may bind keys
with paneleter or with a tool they already use. paneleter binds no key the
user has not chosen; a settings app offers recommended bindings as presets
that one button writes into the hotkey file.

Two rules make a fixed set of panels feel fluid:

- **Empty panels are borrowed by gravity.** An occupied panel grows in its
  gravity direction (downward by default) over empty panels that span exactly
  the same columns. With panels C above F, a window sent to C fills C and F
  together; once a window is sent to F, the first window shrinks back to C.
- **Windows in one panel stack.** They share the panel's frame, each offset a
  little from the one behind it, so the user can see that more than one window
  is there. Bringing a window to the front reorders the cascade.

Gaps separate panels from each other and from the screen edge. Layouts live in
a TOML file that is reloaded as soon as it is saved. The file may hold several
named layouts on the same grid, and each display switches among the layouts
assigned to it.

## Who it is for

People who want windows to land in a few predictable places, chosen by them,
rather than being tiled automatically by a tree — but who still want the
layout to adapt when some of those places are empty.

## Principles

- **The layout is computed, not remembered.** Where every window goes follows
  from the panel definitions and which panels are occupied. That computation
  is pure and platform-independent, and it is where the behaviour is tested.
- **The platform layer is thin.** Each operating system contributes only what
  it must: listing windows, reporting events, applying a frame, raising a
  window. It never decides layout.
- **paneleter moves windows of an existing window manager.** It does not
  replace the system's window manager or compositor.
- **The layout file is the only source of layouts.** Every way of editing a
  layout ends in that file; only which of its layouts is in effect on each
  display is kept at run time. An invalid file never disturbs the windows:
  the last valid layouts stay in effect.
- **Predictable over clever.** Borrowing follows one direction per panel, so
  two panels never compete for the same empty space.

## What it does not do

- Tile windows automatically in a tree (as i3, yabai or AeroSpace do).
- Replace the system's own window management. On macOS it leaves Spaces,
  Mission Control and native full screen to the system, needs no change to
  System Integrity Protection, and does not fight the user: a window moved by
  hand is released from its panel rather than snapped back.
- Act as a Wayland compositor. On Linux it drives compositors that expose an
  IPC for moving windows, and X11 window managers through EWMH.
