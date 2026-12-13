# Placement indicators

On macOS, placement indicators are enabled by default. Set `indicators = false`
in [daemon configuration](daemon-config.md), or pass `--no-indicators`, to
disable them. `--indicators` enables them for a particular run.

When enabled, windows assigned to panels have an opaque colored outline with
a dark contrast edge. The outline follows native rounded corners. Focused
windows use a stronger blue outline; other placed windows use orange.
An unplaced window has no outline, even when its frame happens to match a
panel. Outlines do not take keyboard focus or intercept mouse input.

Outlines follow the actual window frame and disappear when a window is
released, closed, minimized, hidden, or on a Space that is not being shown.
They follow the window's stacking order, so a window in front also covers
the outlines of windows behind it.

A placement command briefly displays the destination panel number. Releasing
a window briefly confirms its release. These messages do not take focus or
block input, and disappear without any action from the user.
