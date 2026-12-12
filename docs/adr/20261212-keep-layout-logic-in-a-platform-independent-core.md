# Keep layout logic in a platform-independent core

Status: Accepted

## Context

paneleter is meant to run on macOS, Windows and Linux. Each system exposes
windows through a different API with its own quirks, and behaviour that is
written against one of them is tested only by driving real windows.

## Decision

All layout and window-state logic lives in one pure core that takes events
(a window appeared, closed, was focused, was sent to a panel; the
configuration changed) and returns commands (set a window's frame, raise a
window). Platform layers only translate system events into core events and
carry out core commands.

## Alternatives considered

- Write each platform's window manager on its own, sharing a configuration
  format. The rules would drift apart between systems.
- Let platform code compute layout with helpers from a shared library. The
  decisions would still be spread across code that cannot run in tests.

## Consequences

- The behaviour is specified and tested once, without a window system.
- A new platform needs only the translation layer.
- Platform quirks that affect geometry, such as invisible window borders,
  are corrected in the platform layer, not in the core.
