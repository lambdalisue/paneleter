# Concept

Paneleter gives windows predictable places on each display. Users choose a
layout, send windows to its panels, and move between those places with the
keyboard or by dragging. Empty space below an occupied panel can extend its
visible area without changing its width or top edge.

## Who it is for

People who use a few familiar window arrangements and want to return to them
without repeatedly positioning and resizing windows. A wide display, a regular
display, and a portrait display can each have a suitable family of layouts.

## The model

A **layout** defines columns and the panels stacked vertically inside each
column, using relative sizes. Panels do not overlap. A **panel assignment**
records a window's place in that layout. Several windows can share one panel;
they form a **stack** whose front window can be changed without splitting the
panel. A **free window** has no assignment and remains under ordinary system
control.

An assignment and its visible area are distinct. An occupied panel can borrow
consecutive empty panels below it in the same column. Assigning a window to one
of those panels returns the borrowed space. Windows in a stack appear in a
small cascade so the other windows remain discoverable.

The configurable **activation key**, Alt by default, is the common entry point
for interaction. Bindings refer to it as `mod`. Holding it reveals the current
panels, combining it with a bound key runs an action, and holding it while
dropping a dragged window assigns that window to the destination panel.

## Configuration and state

Layout definitions describe places, independent of particular displays.
Display rules assign each display an ordered family of available layouts.
Built-in definitions and fallback rules provide suitable choices by display
aspect ratio; personal rules take precedence. Window rules place existing
windows by their attributes.

The selected layout, panel assignments, stack order, and original free-window
frames are state. Snapshots preserve that state across daemon restarts. They
are precise placement instructions evaluated through the same model as
handwritten rules, with separate files and user operations.

## Principles

- **Keep places predictable.** Occupancy changes may extend a panel downward,
  but do not move its base location, renumber it, or change its column.
- **Preserve content arrangement during automatic expansion.** Keep width and
  the top edge fixed; gain visible content by extending the bottom edge.
- **Remember intent; compute geometry.** Save the selected layout and window
  assignments. Compute frames from those facts and the current work area.
- **Give each fact one owner.** Definitions own layout geometry; display rules
  own available layout families; runtime state owns the current selection.
- **Keep decisions platform-independent.** The pure core decides placement;
  platform adapters observe native state and carry out the resulting commands.
- **Coexist with the system.** Paneleter moves existing windows, leaves native
  workspaces and full screen to the OS, and releases windows moved by hand.

## Boundaries

Paneleter does not rearrange all windows into an automatically generated tree,
replace the system window manager or compositor, or launch applications to
satisfy a placement rule. Overlap belongs to windows within a panel's stack,
not to competing panel definitions.
