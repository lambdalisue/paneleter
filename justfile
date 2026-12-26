# Run `nix develop` (or use direnv) first so every tool is on PATH.

set shell := ["bash", "-euo", "pipefail", "-c"]

# List the recipes.
default:
    @just --list

# Format every source.
fmt:
    cargo fmt --all
    nix fmt flake.nix

# Check formatting without changing files.
fmt-check:
    cargo fmt --all --check

# Lint with every warning as an error.
lint:
    cargo clippy --workspace --all-targets -- -D warnings

# Run the tests.
test:
    cargo test --workspace

# Stamp a copy of the manifests the way a release does, so a placeholder the
# release workflow would no longer find fails here, on every OS.
stamp-check:
    tmp=$(mktemp -d) && cp Cargo.toml Cargo.lock "$tmp" && perl scripts/stamp-version.pl 0.0.0-ci "$tmp"

# Workflow files: syntax and expression errors, then security smells. Windows
# has no Nix to provide the tools, and the files are the same on every OS.
workflows:
    @if [[ "$(uname -s)" != MINGW* && "$(uname -s)" != MSYS* ]]; then actionlint && zizmor --min-severity low --config .github/zizmor.yml .; fi

# Everything CI runs.
ci: fmt-check lint test stamp-check install-check workflows

# Build and install a user-owned macOS app and CLI without changing login startup.
install-macos:
    bash scripts/install-macos.sh

# Exercise the signed app installer and interruption rollback only on macOS.
install-check:
    @if [[ "$(uname -s)" == Darwin ]]; then bash scripts/check-install-macos.sh && bash scripts/check-import-identity-macos.sh; fi

# Import the shared release identity from MACOS_SIGNING_P12 and MACOS_SIGNING_PASSWORD.
macos-import-identity:
    bash scripts/import-identity-macos.sh

# What only macOS can check: the tests and the app installer. Formatting and lints of
# the macOS code are checked on Linux, by `ci` and `darwin`.
native-macos: test install-check

# Lint, compile and link macOS Rust code and tests, without executing them.
darwin:
    cargo-zigbuild clippy --locked --workspace --all-targets --target aarch64-apple-darwin -- -D warnings
    cargo zigbuild --locked --workspace --all-targets --target aarch64-apple-darwin
