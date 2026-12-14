# Use one activation key for panel interaction

Status: Superseded by [Grab windows anywhere with the activation key](20261214-grab-windows-anywhere-with-the-activation-key.md)

## Decision

One configurable logical modifier is the activation key for panel interaction.
Bindings name it as `mod`. Holding it reveals panels; using it in a binding
runs an action; holding it when a native window drag ends commits placement
into the panel under the pointer. Alt is the default.

## Alternatives considered

- Repeat a physical modifier in every binding and pointer setting. Changing
  the common interaction key would require coordinating several settings.
- A sequential leader key. It does not express a held state shared by keyboard
  shortcuts, panel discovery, and dragging.
- A persistent interaction mode. It needs an additional exit mechanism and can
  leave ordinary input unexpectedly assigned to Paneleter.

## Consequences

- Keyboard and pointer interactions share a discoverable held state.
- Releasing the key removes the panel overlay and cancels an uncommitted drop.
- Observing the modifier alone does not consume it or synthesize input. Native
  applications can still interpret unbound modifier combinations.
- Revealing panels and committing a drop need no hotkey file; command
  shortcuts are still registered only from it, as
  [Bind global hotkeys in paneleter itself](20261212-bind-global-hotkeys-in-paneleter-itself.md)
  decided.
- Explicit physical-modifier bindings remain available independently of `mod`.

## Context

The same modifier already anchors the user's panel shortcuts. Giving that role
one name lets panel discovery and drag placement follow the same convention.
