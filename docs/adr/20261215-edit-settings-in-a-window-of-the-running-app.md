# Edit settings in a window of the running app

Status: Accepted

## Decision

Paneleter offers a settings window inside its own running process, drawn with
Dioxus in a web view. The window edits the same files a person can write by
hand, and every change takes effect as soon as it is saved, without restarting.

## Alternatives considered

- A separate settings application. It could only read files and send commands,
  so it could not show which displays are connected, which windows a rule
  matches now, or which layout a display uses, without a query protocol that
  exists only for it.
- Native AppKit views. Every control would be written against AppKit, and the
  settings screens could not be tried outside macOS.
- Tauri. It brings a JavaScript front end and a second build system for one
  window, where Dioxus keeps everything in Rust.

## Consequences

- The window shares the main thread and its event loop with window
  management, so the app runs on the event loop the window toolkit drives.
- Files stay the single source of truth. The window rewrites only what a person
  changes in it and keeps the rest of a file, comments included.
- Settings that used to need a restart, such as the activation key, are
  applied while running.

## Context

Every setting lived in TOML files, which suits people who keep dotfiles but not
someone who just installed the app. The settings that matter most, such as
rules, depend on what is connected and open at the moment, which only the
running process knows.
