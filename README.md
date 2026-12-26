# paneleter

A window manager that gives windows predictable places on each display.

**[paneleter.lambdalisue.com](https://paneleter.lambdalisue.com)** shows it at work and explains how to use it.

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

Paneleter runs on Macs with Apple silicon. With Homebrew:

```sh
brew install --cask lambdalisue/tap/paneleter
```

This installs `Paneleter.app` and the `paneleter` command. If you installed
Paneleter another way before, remove that copy first. Without Homebrew,
[install](https://paneleter.lambdalisue.com/docs/install/) a
[release](https://github.com/lambdalisue/paneleter/releases) by hand. Then see
[Getting started](https://paneleter.lambdalisue.com/docs/getting-started/).

### From source

Run inside `nix develop`:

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

Routine CI runs `just ci` and Linux package builds on Linux. `nix develop .#cross -c just darwin` lints, cross-compiles and links macOS Rust code and tests;
it does not run them. Use the **Native verification** workflow manually for
macOS/Windows runtime tests. Native packaging and signing stay in release
workflows; there are no scheduled native builds.

## License

MIT. See [LICENSE](LICENSE).
