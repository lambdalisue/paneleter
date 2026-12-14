# Use user-owned launch agents for CLI-managed startup

Status: Superseded by [Start at login as an app login item](20261215-start-at-login-as-an-app-login-item.md)

## Decision

Manage desktop startup with a user-owned launch agent in the GUI login session.
Keep configuration and captured placements outside the application installation.
The command-line interface owns only its generated service definition.

## Alternatives considered

- Register an app-bundled helper with `SMAppService`. This is appropriate for
  app-managed helpers, but ties registration to an application bundle, while the
  CLI also supports unbundled installations and user-selected configurations.
- Detach a shell process. It has no persistent login lifecycle or service state
  for the user to control.

## Consequences

- Starting, stopping, and disabling login startup are explicit user operations.
- App replacement does not replace configuration or saved placements.
- Service registration, process existence, and window-management readiness need
  separate checks; macOS permissions still require a person's action.

## Context

A foreground development process is not a durable way to run a desktop window
manager. The same settings and recovery behavior must be available at login and
when the user starts the daemon from a terminal.
