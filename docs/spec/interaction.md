# Panel interaction

The activation key is one configurable logical modifier, or a combination of
them, shared by keyboard shortcuts, panel discovery, and drag placement. It
defaults to Alt and is configured as `activation_key` in
[daemon configuration](daemon-config.md). It is active while every modifier of
it is held, by either physical side, and holding other modifiers as well does
not deactivate it. It is held, not tapped as a leader and not
toggled into a persistent mode.

## Keyboard actions

Bindings use `mod` to mean the configured activation key. For example, `mod-h`
means Alt+H with the default setting, and `ctrl-mod-h` means Ctrl+Alt+H.
Changing the setting changes all `mod` bindings together. Explicit modifiers
such as `alt` still refer to their physical logical modifier.

Holding the activation key alone does not run a command. Unbound combinations
retain native behavior; observing the modifier does not consume it. A
registered Paneleter shortcut runs its action rather than reaching the focused
application. The hotkey file remains optional for keyboard actions. A shortcut
acts on the window focused when it is pressed, also when that is another window
of the application focused before.

## Panel discovery

While the activation key is held, show the current layout's base panels on the
managed display under the pointer, in its shown workspace. The overlay follows
the pointer to another display. Labels identify panel numbers and any aliases,
and list apart the hotkeys that focus, move and swap into each panel, whether
bound to its number or alias or to a direction from the focused window's panel.
The panel holding the focused window is marked apart from the others.
Show base areas, including empty borrowed panels, so every placement
destination remains discoverable. The overlay does not obscure the distinction
between those destinations and a window's expanded area.

Those hotkeys act on the focused window, so they are listed only on the display
that shows it. Every other managed display that a display command reaches from
the focused window is covered whole with its direction and the hotkeys bound to
focusing it and to moving the focused window to it. Hints follow focus and
layout changes made while the key is held.

The overlay takes neither keyboard focus nor pointer input. Releasing the key
removes it, even when no shortcut was used. This held-key overlay is separate
from persistent placement outlines; disabling outlines does not disable panel
discovery. Placement outlines are shown only while windows are at their panel positions.

## Overlay settings

`config.toml` accepts an optional `overlay` table of colors for what the
activation key reveals. Each is `#RRGGBB` or `#RRGGBBAA`, and its alpha sets
how strongly that part shows. Omitted values use the defaults shown here.
Settings take effect when `config.toml` is saved.

```toml
[overlay]
panel_fill = "#007AFF1A"
panel_border = "#007AFF99"
focused_fill = "#34C75938"
focused_border = "#34C759D9"
target_fill = "#007AFF59"
target_border = "#007AFFE6"
display_fill = "#00000040"
display_border = "#FFFFFF66"
card = "#000000BF"
```

`panel_*` paints every panel, `focused_*` the panel holding the focused window,
and `target_*` the panel a drag would drop into. `display_*` covers the other
displays, and `card` is the background behind each label's text.

## Drag placement

Pressing the primary pointer button over a managed window while the activation
key is held grabs that window wherever it was pressed, and Paneleter moves it
with the pointer. The press, drag and release go to Paneleter rather than the
application. A press and release without movement only focuses the window.
A menu or floating panel in front of the window keeps the click, but another
application's overlay that covers a whole display, such as a notification
layer, does not stop the grab.

A native window drag can begin before or after the activation key is pressed.
From the start of a grab or native drag until its completion, retain the pre-drag assignment and
original free frame for deciding whether to commit a placement or release.
The dragged window's frame may move during this transaction; that does
not trigger snapping or an early release. Non-drag manual moves and resizes
retain their ordinary release behavior.
While dragging with the key held, highlight the base panel under the pointer
as the candidate destination. The pointer determines the target, not the window
center. Gaps, unmanaged displays, and unavailable workspaces have no target.
A preview does not change assignments or borrow space.

Releasing the pointer to end a grab or a native drag while the activation key
is held commits placement into the highlighted panel, using the same assignment
behavior as a placement command. It can move a window across displays. Ordinary directional
navigation flags do not restrict this explicit pointer destination.

For a free window, the original free frame is the frame at the start of that
drag. An already placed window retains its original free frame across a
successful drag placement. The source is not released merely because native
movement events occur during this drag transaction. A drag that ends without
a commit follows normal manual-move behavior and releases an assigned window.

Releasing the activation key removes the preview without committing, so a
release of the pointer after it is an ordinary manual move; if the same drag is
still active, pressing the key again can select a new target. A pointer release
with no valid target leaves the window where it was dropped and does not snap
to the nearest panel. Closing or losing access to the dragged window cancels
the candidate as well.
On a platform that cannot observe the required drag or modifier state, report
drag placement as unavailable rather than inventing a destination.

On macOS, the system's own tiling while dragging with Option held also acts on
a native title-bar drag. With Alt as the activation key, turn that tiling off
in System Settings so it does not move the window after Paneleter places it.
A grab is not a native drag and is not affected.
