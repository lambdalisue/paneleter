# Bind global hotkeys in paneleter itself

Status: Accepted

## Context

Sending windows to panels is done many times a day, so it has to be one
keystroke away. Leaving key bindings to another tool, such as skhd or
Karabiner-Elements, means a user cannot use paneleter until they have
installed and configured a second program.

Layouts and key bindings change for different reasons. Layouts follow the
displays at hand and are rewritten by every way of editing them, a visual
editor included; key bindings follow the user's hands and stay the same from
one machine to the next.

Any global hotkey paneleter takes is a key some other application loses.

## Decision

paneleter binds global hotkeys itself, from a hotkey file of its own,
separate from the layout file. Without that file it binds no keys at all;
recommended bindings are offered as presets that a settings app writes into
the file with one action. Every action a hotkey triggers is also a CLI
command that talks to the daemon, so a user who prefers another tool for key
bindings can leave paneleter's hotkeys unused.

## Alternatives considered

- Offer only the CLI and leave key bindings to other tools. It keeps
  paneleter smaller, but it does not work on its own out of the box.
- Keep the bindings in the layout file. One file is simpler to find, but a
  writer of layouts would rewrite the bindings too, and sharing bindings
  between machines would drag their layouts along.
- Bind a default set of keys when no hotkey file exists. It works at once,
  but it takes keys from other applications before the user has agreed to it.

## Consequences

- The hotkey file is watched and reloaded on its own; an invalid one leaves
  the previous bindings in effect without touching the layouts, and the other
  way round.
- A binding names panels and layouts by name, so it is not checked against
  the layout file: an action that names something the layout in effect lacks
  does nothing.
- A preset is a hotkey file's content, so applying one leaves a file the
  user can read and change like any other.
- Each platform layer reports hotkey presses as events; the core turns a
  press into the action its binding names, like any other event.
- Where the system restricts global hotkeys, such as under Wayland, the
  platform layer binds them through the compositor's own interface, and
  hotkeys are unavailable where it has none.
