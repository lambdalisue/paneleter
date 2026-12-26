# Running Paneleter

On macOS, Paneleter is an app. Opening `Paneleter.app` starts window
management with the [daemon configuration](daemon-config.md) and its recovery
policy. It shows no Dock icon and no window, only an item in the menu bar. It
does not need administrator privileges.

Opening the app again while it runs opens the [settings window](settings.md)
instead of starting a second copy. So does `paneleter settings`. At most one
Paneleter manages windows at a time, whether it was opened as the app or
started with `paneleter daemon` from a terminal; a second one reports that a
daemon is already running.

## Opening at login

The settings window has a switch to open Paneleter at login. It registers the
app itself as a login item, so it appears under Login Items in System Settings,
and turning it off in either place turns it off in both. Only the app can open
at login; `paneleter daemon` started from a terminal cannot.

Opening at login does not prompt for permissions. When Accessibility access is
missing, the menu bar item says so and Paneleter waits until it is granted.

A launch agent written by an earlier version's `service install` is removed the
first time the app opens, and opening at login is turned on in its place if the
agent was enabled.

## Installing

Use an app installed at a persistent path; a temporary build directory is not a
durable installation. The macOS installation recipe supplies `Paneleter.app`
and a command-line symlink, while preserving configuration and snapshots.
Installing the app does not turn on opening at login by itself. Local
installation reuses the shared release signing identity. See
[local signing](signing-macos.md) for setup, trust, and explicit identity
selection. Updating under that same identity preserves the app's designated
requirement. Switching from ad-hoc signing changes that identity and requires a
new Accessibility grant; signing never grants that permission automatically.

The Homebrew cask supplies the same app and command from the latest release.
Upgrading or uninstalling through Homebrew quits a running Paneleter; an
upgrade does not open it again. Both keep configuration and snapshots, unless
uninstalling with `--zap`.

When opened as the app, Paneleter writes its log to
`~/Library/Logs/Paneleter/paneleter.log`. Started from a terminal, it logs to
standard error.

| Command    | Behavior                                                        |
| ---------- | --------------------------------------------------------------- |
| `status`   | Checks whether the daemon answers control requests              |
| `settings` | Opens the settings window of the running daemon                 |
| `quit`     | Saves the latest snapshot and exits the running daemon normally |

## Menu bar

While paneleter runs on macOS, it shows an item in the menu bar, whether it was
opened as the app or started from a terminal. Its menu opens the settings
window, pauses or resumes window management, and quits paneleter.

While paused, paneleter moves no window and leaves its hotkeys, the activation
key and the pointer to applications. It keeps following windows, so a window
moved, resized or dragged meanwhile keeps its panel; a window closed meanwhile
frees its panel. Resuming moves every placed window back into its panel and
binds the hotkeys again. The menu bar item looks dimmed while paused.

Quitting from the menu acts like `quit`: it saves the latest snapshot and exits
normally. A Paneleter that opens at login opens again at the next login.
