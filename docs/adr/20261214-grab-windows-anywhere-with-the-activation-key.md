# Grab windows anywhere with the activation key

Status: Accepted; supersedes [Use one activation key for panel interaction](20261213-use-one-activation-key-for-panel-interaction.md)

## Decision

One configurable modifier, or a combination of modifiers held together, is the
activation key for panel interaction. Bindings name it as `mod`, and Alt is the
default. Holding it reveals panels; using it in a binding runs an action.

Pressing the primary pointer button over a managed window while the key is
held grabs that window wherever it was pressed: paneleter moves the window with
the pointer, and the press, the drag and the release do not reach the
application. Releasing the button while the key is still held commits placement
into the panel under the pointer, for a grabbed window and for a native
title-bar drag alike. Releasing the key before the button cancels the
placement.

## Alternatives considered

- Commit only native title-bar drags. The title bar is a narrow target, and
  some applications draw none of their own.
- Watch the pointer without taking it. The application would still receive the
  press and start its own selection or drag under the moving window.
- Cancel with a separate key such as Escape. Letting go of the key that started
  the interaction already expresses "never mind", without a second hand.
- A sequential leader key or a persistent interaction mode. Neither expresses
  a held state shared by keyboard shortcuts, panel discovery and dragging, and
  a mode needs its own exit.

## Consequences

- Paneleter needs an event tap that may withhold pointer events, which the
  Accessibility permission already covers.
- With the key held, a click or drag over a managed window belongs to
  paneleter; an application's own activation-key click is no longer available
  there.
- The modifier alone is still not consumed, and unbound key combinations still
  reach applications.
- Revealing panels and committing a drop need no hotkey file; command
  shortcuts are still registered only from it, as
  [Bind global hotkeys in paneleter itself](20261212-bind-global-hotkeys-in-paneleter-itself.md)
  decided.
- Explicit physical-modifier bindings remain available independently of `mod`.

## Context

Placing a window by dragging it into a panel required aiming at its title bar
and committing with the key held, while an ordinary drag released the window.
Window managers commonly let a held modifier move a window from any point
inside it, which makes the drag the quick way to reach a panel.
