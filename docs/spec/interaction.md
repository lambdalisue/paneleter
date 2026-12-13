# Panel interaction

The activation key is one configurable logical modifier shared by keyboard
shortcuts, panel discovery, and drag placement. It defaults to Alt and is
configured as `activation_key` in [daemon configuration](daemon-config.md).
Either physical side of that modifier activates it; holding both sides keeps
it active until both are released. It is held, not tapped as a leader and not
toggled into a persistent mode.

## Keyboard actions

Bindings use `mod` to mean the configured activation key. For example, `mod-h`
means Alt+H with the default setting, and `ctrl-mod-h` means Ctrl+Alt+H.
Changing the setting changes all `mod` bindings together. Explicit modifiers
such as `alt` still refer to their physical logical modifier.

Holding the activation key alone does not run a command. Unbound combinations
retain native behavior; observing the modifier does not consume it. A
registered Paneleter shortcut runs its action rather than reaching the focused
application. The hotkey file remains optional for keyboard actions.

## Panel discovery

While the activation key is held, show the current layout's base panels on each
managed display in its shown workspace. Labels identify panel numbers and any
aliases. Show base areas, including empty borrowed panels, so every placement
destination remains discoverable. The overlay does not obscure the distinction
between those destinations and a window's expanded area.

The overlay takes neither keyboard focus nor pointer input. Releasing the key
removes it, even when no shortcut was used. This held-key overlay is separate
from persistent placement outlines; disabling outlines does not disable panel
discovery. Existing outlines continue to follow each window's actual frame.

## Drag placement

A native window drag can begin before or after the activation key is pressed.
From native drag start until completion, retain the pre-drag assignment and
original free frame for deciding whether to commit a placement or release.
The dragged window's native frame may move during this transaction; that does
not trigger snapping or an early release. Non-drag manual moves and resizes
retain their ordinary release behavior.
While dragging with the key held, highlight the base panel under the pointer
as the candidate destination. The pointer determines the target, not the window
center. Gaps, unmanaged displays, and unavailable workspaces have no target.
A preview does not change assignments or borrow space.

Releasing the pointer to end the drag while the activation key is held commits
placement into the highlighted panel, using the same assignment behavior as a
placement command. It can move a window across displays. Ordinary directional
navigation flags do not restrict this explicit pointer destination.

For a free window, the original free frame is the frame at the start of that
drag. An already placed window retains its original free frame across a
successful drag placement. The source is not released merely because native
movement events occur during this drag transaction. A drag that ends without
a commit follows normal manual-move behavior and releases an assigned window.

Releasing the activation key removes the preview without committing; if the
same drag is still active, pressing it again can select a new target. A pointer
release with no valid target leaves the native drop as performed and does not
snap to the nearest panel. Escape cancels Paneleter's candidate for the remainder
of that drag without promising to undo the operating system's native move.
Closing or losing access to the dragged window cancels the candidate as well.
On a platform that cannot observe the required drag or modifier state, report
drag placement as unavailable rather than inventing a destination.
