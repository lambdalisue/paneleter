# Command line

`paneleter` is both the daemon that manages windows and the command that
talks to it. Every command below acts on the running daemon, and the same
words, without `paneleter`, are what a binding in the hotkey file runs.

See [daemon configuration](daemon-config.md) for persistent settings, setup,
and validation, and [running Paneleter](service.md) for the app, opening at
login and lifecycle commands. These local management commands do not act on the focused window.

## Running the daemon

`paneleter daemon` starts the daemon; it reads the layout file and the
hotkey file and keeps watching them. Commands that act on the daemon report an error and
exit with a non-zero status when no daemon is running. Local setup commands remain available without it.

## Acting on the focused window

The commands act on the window that has the focus and on the display it is
on. When no managed window has the focus, a command that needs one does
nothing.

| Command                       | What it does                                                                      |
| ----------------------------- | --------------------------------------------------------------------------------- |
| `toggle`                      | Places a free window at its center, or restores a placed window to its free frame |
| `place --center`              | Places the window in the panel at its center                                      |
| `place <panel>`               | Sends the window to a panel, named by its number or alias                         |
| `swap <direction>`            | Exchanges the focused window with the front window in the neighboring panel       |
| `swap panel <panel>`          | Exchanges the focused window with the front window in a panel, named by its number or alias |
| `move <direction>`            | Sends the window to the panel next to its own                                     |
| `move display <direction>`    | Sends the window to the display next to its own                                   |
| `focus stack <next/previous>` | Focuses the next or previous window in the same panel                             |
| `focus panel <panel>`         | Focuses the front window in a panel, named by its number or alias                 |
| `focus <direction>`           | Focuses the window in the panel next to the focused one                           |
| `focus display <direction>`   | Focuses a window on the display next to the focused one                           |
| `layout use <name>`           | Puts one of the display's layouts in effect                                       |
| `layout next`                 | Switches to the next layout in the display's list, wrapping to the first          |

A direction is `left`, `right`, `up` or `down`.

A command that names a panel or layout the display does not have does
nothing. `layout use` accepts only a layout listed for that display, and
changes only which layout is in effect: the layout file is never written.
`layout next` uses the same display and the ordered family selected by its
[display policy](display-policies.md).

Changing layouts reassigns every placed window to a new panel, keeping
existing stacks together. Each old panel prefers the new panels with the
largest overlap in screen proportions, before downward expansion. Equally
suitable destinations are balanced deterministically. See [panels](panels.md)
for the assignment model. Unplaced windows stay where they are. The same reassignment
applies when reloading a changed layout file.

`focus panel` stays on the focused window's display and Space. An empty
panel leaves the focus unchanged.

## Moving between panels

`move` and `focus` first look on the focused window's display. When there
is no destination in that direction there, `navigation` in the layout file
controls whether they continue to a neighboring display. Focus crosses by
default; window movement stays on the current display by default. The
explicit `move display` and `focus display` commands always target another
display.

An unplaced window uses the panel containing its center as the starting
panel for `move` and `focus`. Directional focus also considers unplaced
windows as destinations, using the panels at their centers, without
assigning or moving those windows. `place --center` places it directly in that panel.
Inferring a panel uses base areas, before downward expansion. A center
in a gap or outside all panels selects the nearest panel; a tie selects
the first panel in layout order. If the window's frame cannot be read,
neither command moves it.

`move` sends the window to the nearest panel lying beside its panel in that
direction — one that shares part of its span across the direction, such as a
panel to the right that overlaps it in rows. Empty panels count, including
one the window's panel has borrowed. When no panel lies beside it, the
window stays.

`focus` goes to the nearest window shown in that direction, judging each
occupied panel by the area it covers on screen, borrowed panels included.
Panels lying beside the focused one come first; when there are none, the
nearest panel anywhere in that direction is taken. Empty panels are skipped.
Within a panel, the window in front is focused.

## Moving between displays

`move display` sends the window to the display next to its own in that
direction, into the panel on the side it enters from — for `left`, a panel
on the right side of that display's layout — choosing the one nearest to where
the window was.

`focus display` focuses the window that last had the focus on the display
next to the focused one in that direction. If that window has closed or
is on a Space no longer shown, or none has been focused there yet, a window
on the display's shown Space is selected instead. Empty displays are not
focus destinations.

A display without a resolved layout family is not a destination.

## Moving within a stack

`focus stack next` and `focus stack previous` cycle through the windows in
the focused window's panel and Space, wrapping at either end. The cycle
follows the order windows were placed in the panel; focusing a window does
not change that order. Placing a window again puts it at the end. A stack
with only one window leaves the focus unchanged.

## Restoring a free window

`toggle` on an unplaced window behaves like `place --center`. On a placed
window, it removes the panel assignment and restores the position and size
recorded immediately before placement. Moving between panels or changing
layouts keeps that original frame. Moving a window manually releases it;
its next placement records its new free frame. During a native drag, release is
deferred until completion so an activation-key drop can preserve the original
frame; see [panel interaction](interaction.md). Restoring a window reflows the
other windows that shared its panel. If the original frame could not be
read, a placed window stays assigned.

## Swapping windows

`swap <direction>` exchanges the focused window with the window `focus` would
reach in that direction, so an empty panel in between does not stop it. It
leaves the other windows in each stack in place. With no window that way, it
acts like `move`, into the empty neighboring panel. The focused
window keeps the focus. Unplaced source and destination windows use the
panels at their centers; swapping places them in the destination panels.
The original free frames remain available through `toggle`.

`swap panel <panel>` exchanges the same way with the front window of the named
panel on the focused window's display and Space. An empty panel acts like
`place`; the window's own panel leaves everything as it is.

`navigation.move_cross_display` also controls whether a swap may continue
to the neighboring display when no panel is available on the current one.
