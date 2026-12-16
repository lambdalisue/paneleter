# paneleter

A window manager that gives windows predictable places on each display.

Paneleter provides layouts for wide, regular, and portrait displays, selected
automatically by aspect ratio. Personal display rules choose which layouts a
display can use; custom definitions describe columns and rows using relative
sizes.

Hold the **activation key** (Alt by default) to reveal panels. Use its shortcuts
to focus, move, or swap windows, or hold it while dropping a dragged window into
a panel. Bindings refer to this configurable key as `mod`.

An occupied panel expands downward into empty panels in its column, preserving
its width and top edge. Adding a window below returns that space. Windows in
one panel form a cascade; their original free frames remain available for
release. Snapshots restore the chosen layouts and window assignments.

```toml
# layouts.toml: a custom layout, independent of display matching

[layouts.work]
columns = [2, 1]
rows = [1, 1]
aliases = { main = 1 }
```

See the [layout format](docs/spec/layout-file.md),
[standard layouts and display policies](docs/spec/display-policies.md), and
[activation-key interaction](docs/spec/interaction.md).

## Install

Each [GitHub release](https://github.com/lambdalisue/paneleter/releases)
attaches `paneleter-<version>-macos-arm64.zip`, Paneleter.app for Apple
silicon, with its SHA-256 checksum. The app is signed by a self-signed
certificate and not notarized, so macOS quarantines the download; clear the
quarantine before the first launch:

```sh
ditto -x -k paneleter-<version>-macos-arm64.zip ~/Applications
xattr -dr com.apple.quarantine ~/Applications/Paneleter.app
mkdir -p ~/.local/bin
ln -s ~/Applications/Paneleter.app/Contents/MacOS/paneleter ~/.local/bin/paneleter
```

Then continue with `paneleter config init` as below.

To build and install from source instead, run inside `nix develop`:

```sh
just macos-import-identity  # once, with the shared signing secrets in the environment
just install-macos
~/.local/bin/paneleter config init
~/.local/bin/paneleter config check
open ~/Applications/Paneleter.app
```

This installs `~/Applications/Paneleter.app` and `~/.local/bin/paneleter`.
Existing configuration is preserved. Add `~/.local/bin` to your `PATH` to use
`paneleter` directly. Open Paneleter.app and grant it Accessibility access in
System Settings if needed. Its menu bar item opens the settings window, where
"Open at login" starts it with each login.

Use `PANELETER_APP_DIR` and `PANELETER_BIN_DIR` to select other install directories.
Local builds use the existing shared `lambdalisue Release` certificate, the same
identity used for releases. Set `MACOS_SIGNING_P12` and `MACOS_SIGNING_PASSWORD`
from the signing secret store before the one-time import; no new certificate is
created. Existing keychain identities are reused. Other builders can select
their own existing identity through `PANELETER_CODESIGN_IDENTITY` or
`APPLE_SIGNING_IDENTITY`. Explicit `PANELETER_CODESIGN_IDENTITY=-` permits
disposable ad-hoc builds whose updates can require permissions again. Switching
from an ad-hoc build to a certificate-signed build requires a new Accessibility
grant. See [macOS signing](docs/spec/signing-macos.md) for details.
See [running Paneleter](docs/spec/service.md) for opening at login, logs, and
permission diagnostics, and the [settings window](docs/spec/settings.md) for
what it edits.

## Usage

The daemon restores the latest saved layouts and placements by default and
updates the snapshot every two seconds. Recovery does not launch applications.

```sh
paneleter doctor                        # validate settings and permissions
paneleter settings                      # open the settings window
paneleter daemon                        # restore latest
paneleter daemon --restore none         # start without recovery
paneleter snapshot save work            # save the current arrangement
paneleter snapshot restore work         # restore existing windows
paneleter daemon --restore work         # use a named snapshot at startup
paneleter rules apply                   # arrange windows matching rules.toml
```

See [daemon configuration](docs/spec/daemon-config.md) for persistent settings.
See [placement recovery](docs/spec/recovery.md) for matching rules, storage,
and startup options. Snapshot JSON and handwritten TOML files share the rule evaluator.

## Development

Enter the development shell with `nix develop` (or copy `.envrc.sample` to
`.envrc` and `direnv allow`), then:

```sh
just fmt   # format every source
just ci    # everything CI runs: format check, lint, tests
```

The design lives in [docs/concept.md](docs/concept.md), the decisions behind it
in [docs/adr/](docs/adr/), and the behaviour it promises in
[docs/spec/](docs/spec/).

Routine CI runs `just ci` and Linux package builds on Linux. `nix develop .#cross -c just darwin` cross-compiles and links macOS Rust code and tests;
it does not run them. Use the **Native verification** workflow manually for
macOS/Windows runtime tests. Native packaging and signing stay in release
workflows; there are no scheduled native builds.

## License

MIT. See [LICENSE](LICENSE).
