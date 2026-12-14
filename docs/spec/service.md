# Desktop service

On macOS, paneleter can run as a user-owned login service. It runs in the user's
GUI session with the same configuration and recovery policy used by a foreground
daemon. It does not need administrator privileges.

`service install [--config PATH]` validates the configuration, writes the managed
login definition, and starts the service. The configuration must exist. `service install --dry-run` prints the planned
definition without writing files, stopping a daemon, or registering a service.
Paths to
the executable and configuration are absolute. The executable resolves to its
physical path so an app-installed command points inside its application bundle.
Run `service install` again if the installed executable moves to a different path. The service inherits the install
command's user, temporary, XDG configuration, state, and runtime paths and
`RUST_LOG` setting. Other environment variables are not copied. Later service
operations use the saved environment for configuration validation and graceful
shutdown, even when the calling shell has different runtime or state paths.
Unspecified XDG settings are captured as unset rather than inherited from a
different login environment.

Use an installed executable at a persistent path; a temporary build directory
is not a durable installation. The macOS installation recipe supplies
`Paneleter.app` and a command-line symlink, while preserving configuration and
snapshots. Installing the app does not enable login startup by itself. Local installation reuses the shared release signing identity. See
[local signing](signing-macos.md) for setup, trust, and explicit identity
selection. Updating under that same identity preserves the app's designated
requirement. Switching from ad-hoc signing changes that identity and requires a
new Accessibility grant; signing never grants that permission automatically.

| Command                 | Behavior                                                                           |
| ----------------------- | ---------------------------------------------------------------------------------- |
| `service start`         | Enables login startup and starts the installed service                             |
| `service stop`          | Stops the daemon and disables login startup                                        |
| `service restart`       | Validates its saved configuration and restarts the service                         |
| `service uninstall`     | Stops and removes the login definition; retains configuration, snapshots, and logs |
| `service status`        | Reports the login definition, log path, and launchd state                          |
| `service logs`          | Prints the last 100 log lines                                                      |
| `service logs --follow` | Continues printing new log output until interrupted                                |
| `status`                | Checks whether the daemon answers control requests                                 |
| `quit`                  | Saves the latest snapshot and exits the running daemon normally                    |

Stopping or restarting an available daemon requests a graceful exit after
saving its latest snapshot. A daemon that does not support health checks or
cannot acknowledge shutdown must be stopped before the service can be changed.
A normal `quit` does not disable login startup. Unexpected failures are retried
by launchd with throttling.

A failed registration restores the previous definition and attempts to restore
its prior loaded and enabled state. A failed shutdown leaves the definition and
registration unchanged. Failures while restoring the previous service are
reported alongside the original error.

The service definition lives at
`~/Library/LaunchAgents/io.github.lambdalisue.paneleter.plist`. Logs go to
`~/Library/Logs/Paneleter/paneleter.log`. Service management refuses to overwrite
or remove a preexisting definition it does not manage.

Registration and process startup do not prove readiness. Use `status` and
`doctor` to check configuration and permissions, and inspect `service logs` for
startup failures. Background startup does not repeatedly display permission
prompts. Grant Paneleter Accessibility access in System Settings when needed;
the service retries after permission becomes available. macOS background-item
controls may also prevent a disabled service from starting.

## Menu bar

While paneleter runs on macOS, it shows an item in the menu bar, whether it runs
as the service or from a terminal. Its menu pauses or resumes window management
and quits paneleter.

While paused, paneleter moves no window and leaves its hotkeys, the activation
key and the pointer to applications. It keeps following windows, so a window
moved, resized or dragged meanwhile keeps its panel; a window closed meanwhile
frees its panel. Resuming moves every placed window back into its panel and
binds the hotkeys again. The menu bar item looks dimmed while paused.

Quitting from the menu acts like `quit`: it saves the latest snapshot and exits
normally, so the service does not start paneleter again before the next login.
