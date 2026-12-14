# Panels and window assignments

A panel is a stable place in a layout. A window is either free or assigned to
one panel on one display and native workspace. Several assigned windows form a
stack. Windows placed in different panels have non-overlapping panel areas.
Panel occupancy is independent for each native workspace (Space on macOS).

## Base and effective areas

The base area follows only from the layout and current display work area. The
effective area includes empty panels borrowed below it. Borrowing never changes
the panel's identity, number, alias, or window assignments.

With gravity enabled, an occupied panel borrows consecutive empty panels
immediately below it in the same column, stopping at the next occupied panel or
the bottom of the column. Its width and top edge stay fixed. It never expands
upward or sideways. With gravity disabled, effective and base areas coincide.

When a borrowed panel receives a window, the borrower shrinks to make room.
Removing the last window from a panel can let an occupied panel above extend
into it. Hidden or minimized windows retain their assignments but do not occupy
space for expansion while they are unavailable. Another Space's assignments do
not block expansion in the shown Space.

The fixed-width and fixed-top promise concerns occupancy-driven expansion.
Explicit layout changes, work-area changes, and changes to cascade depth can
resize or reposition windows according to their own behavior.

## Stacks and release

A stack uses the panel's effective area. Cascade presentation follows native
front-to-back order. Stack cycling follows placement order; bringing a window
forward does not change that cycle. Assigning it again puts it at the end.
Moving the front window also brings its outline forward with it.

The first placement records a window's original free frame. Moving it between
panels or changing layouts preserves that frame. Toggling an assigned window
releases it and restores the recorded frame. Manual moves or resizes release
it without snapping it back; the next placement records a new original frame.
During a native window drag, the release decision waits until drag completion
so a late activation-key press can turn the drop into a panel placement. See
[panel interaction](interaction.md) for that transaction.
If the original frame cannot be read, placement cannot promise release to it
and the failure is reported without creating an incomplete assignment.

## Changing layouts

A layout change reassigns every placed window on the affected display. Windows
sharing an old panel move together; free windows are untouched. Destinations
follow the spatial overlap of old and new base areas in display proportions.
Equally suitable destinations are balanced to avoid unnecessary concentration,
with deterministic choices. Expansion and cascade frames are computed from the
complete resulting assignments, not from intermediate moves.

Switching back to a layout returns each window to the panel it held there, as
long as only layout changes have moved it since. A window placed by hand in
between, or opened in between, takes the overlap mapping instead. Switching from
three columns to two and back therefore undoes the stacking the narrower layout
forced.

Reloading edited definitions uses the same behavior as switching layouts, except
that it forgets the panels remembered for returning.
Borrowed areas never bias reassignment or silently split an old stack.
The detailed overlap and balancing cases belong in core tests.

## Navigation geometry

Window movement uses base panel areas and includes empty panels, even ones
currently borrowed. Focus navigation uses visible effective areas and skips
empty destinations. Looking for a free window's starting panel uses its center
and base areas; a center in a gap or outside the panels uses the nearest one.
An exact tie follows panel number. Inferring a panel does not assign a window.

See [command line](cli.md) for actions and [panel interaction](interaction.md)
for activation-key and drag behavior.
