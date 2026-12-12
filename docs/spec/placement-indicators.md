# Placement indicators

On macOS, placement indicators are experimental and disabled by default.
Start the daemon with `PANELETER_ENABLE_INDICATORS=1` to enable them.

When enabled, windows assigned to panels have a thin accent-colored outline.
The outline follows rounded corners and is stronger on the focused window.
An unplaced window has no outline, even when its frame happens to match a
panel. Outlines do not take keyboard focus or intercept mouse input.

Outlines follow the actual window frame and disappear when a window is
released, closed, minimized, hidden, or on a Space that is not being shown.
They follow the window's stacking order, so a window in front also covers
the outlines of windows behind it.

A placement command briefly displays the destination panel number. Releasing
a window briefly confirms its release. These messages do not take focus or
block input, and disappear without any action from the user.
