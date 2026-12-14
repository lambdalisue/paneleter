# Start at login as an app login item

Status: Accepted; supersedes [Use user-owned launch agents for CLI-managed startup](20261213-use-user-owned-login-agents.md)

## Decision

People start Paneleter by opening `Paneleter.app`, and the app itself registers
as a login item when they turn on opening at login. The command line no longer
manages a login service.

## Alternatives considered

- Keep the launch agent that the command line writes. Starting at login then
  needs a terminal command, and macOS lists the agent as a background item
  apart from the app people opened, so turning it off in System Settings and
  in Paneleter are two different things.
- Register a helper inside the bundle. A helper is a second process to start,
  stop and grant Accessibility to, while the app already does all of that.

## Consequences

- Opening at login is a switch in the settings window and in System Settings,
  and both show the same state.
- Login startup needs the app bundle. `paneleter daemon` from a terminal still
  runs window management for development, but it does not start at login.
- A launch agent written by an earlier version has to be removed when the app
  is installed, or two copies would start at login.

## Context

Paneleter now has a settings window and runs as an app people open. Users
expect such an app to offer "open at login" itself, the way other menu bar apps
do, rather than ask for a command-line installation step.
