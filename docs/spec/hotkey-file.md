# Hotkey file

paneleter binds global hotkeys from one TOML file, apart from the layout
file. This document describes that file in full, for the people who write
it.

## Where the file is

paneleter reads `paneleter/hotkeys.toml` in the same directory as the layout
file. The daemon takes another path with `--hotkeys`.

Without the file, paneleter registers no command shortcuts. Observing the
activation key for panel discovery and drag placement is independent of that
file; see [panel interaction](interaction.md).

## Loading and reloading

paneleter watches the file and applies it each time it is saved. A file that
cannot be read, is not valid TOML, or breaks any rule below is reported, and
the bindings that were in effect before stay in effect. The report names the
key at fault. The layout file is not affected either way.

Keys that this document does not describe are errors, so a misspelt key is
reported rather than ignored.

A hotkey that the system or another application already holds is reported
and left unbound; the other bindings still take effect.

## Example

```toml
[bindings]
"mod-h" = "focus left"
"mod-j" = "focus down"
"mod-k" = "focus up"
"mod-l" = "focus right"
"ctrl-mod-h" = "move left"
"shift-mod-h" = "swap left"
"mod-left" = "focus display left"
"ctrl-mod-left" = "move display left"
"mod-n" = "focus stack next"
"mod-p" = "focus stack previous"
"ctrl-mod-space" = "layout next"
"ctrl-mod-return" = "toggle"
```

## Top level

| Key        | Type              | Default | Meaning                                     |
| ---------- | ----------------- | ------- | ------------------------------------------- |
| `bindings` | table of commands | empty   | Hotkeys, each mapped to the command it runs |

The same bindings apply whatever layout is in effect.

## A binding

Each key of `bindings` is a hotkey, and its value is the command it runs.

### The hotkey

A hotkey is one or more modifiers and one key, joined by `-`, in lower case.
The modifiers may come in any order, and the key comes last.

- `mod` resolves to every modifier of the activation key in daemon
  configuration. It names held modifiers, not a sequential leader key.
- Physical logical modifiers: `ctrl`, `alt`, `shift` and `super`. `cmd` is another name for
  `super`, and `opt` another name for `alt`, as they are labelled on a Mac.
  `super` is the Windows key on Windows.
- Keys: the letters `a` to `z` and the digits `0` to `9`, named by the
  character the key types in the active keyboard layout; `f1` to `f20`;
  `left`, `right`, `up`, `down`, `space`, `tab`, `return`, `escape`,
  `backspace`, `insert`, `delete`, `home`, `end`, `pageup` and `pagedown`.

A hotkey needs at least one modifier other than `shift`, unless its key is a
function key, so that a binding never takes a key away from typing. Two
bindings of the same modifiers and key, however they are written, are an
error. Resolution of `mod` happens before duplicate checks and typing-safety
checks. Repeated modifiers collapse into one; `ctrl-mod-h` with Ctrl as the
activation key collides with `mod-h`. A failed reload keeps the previous
bindings. Changing the activation key validates all resolved bindings again; a key
that makes them collide is rejected rather than dropping bindings silently.

### The command

A command is written exactly as it is after `paneleter` on the command line,
such as `place 1` for `paneleter place 1`. Any CLI command that acts on
the running daemon may be bound, and nothing else. A command that names a
panel or layout the layout in effect does not have does nothing when the
hotkey is pressed, as on the command line.
