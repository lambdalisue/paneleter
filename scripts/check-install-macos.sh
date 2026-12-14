#!/usr/bin/env bash
set -euo pipefail
[[ "$(uname -s)" == Darwin ]] || exit 0
cd -- "$(dirname -- "$0")/.."
root="$(mktemp -d "${TMPDIR:-/tmp}/paneleter-install-check.XXXXXX")"
trap 'rm -rf -- "$root"' EXIT
export PANELETER_CODESIGN_IDENTITY=-
export PANELETER_APP_DIR="$root/apps"
export PANELETER_BIN_DIR="$root/bin"
mkdir "$root/build-bin" "$root/artifacts"
cat > "$root/artifacts/paneleter" <<'BINARY'
#!/usr/bin/env bash
echo 'paneleter 0.0.0-install-check'
BINARY
chmod +x "$root/artifacts/paneleter"
cat > "$root/build-bin/cargo" <<'CARGO'
#!/usr/bin/env bash
printf '{"reason":"compiler-artifact","target":{"name":"paneleter"},"executable":"%s"}\n' "$PANELETER_TEST_ARTIFACT"
CARGO
chmod +x "$root/build-bin/cargo"
PATH="$root/build-bin:$PATH" PANELETER_TEST_ARTIFACT="$root/artifacts/paneleter" bash scripts/install-macos.sh > "$root/artifact.log" 2>&1
cmp "$root/artifacts/paneleter" "$PANELETER_APP_DIR/Paneleter.app/Contents/MacOS/paneleter"

# A release attaches the app the installer would publish, named by its version.
bash scripts/package-macos.sh "$root/artifacts/paneleter" "$root/dist" > "$root/package.log" 2>&1
package="$root/dist/paneleter-0.0.0-install-check-macos-$(uname -m).zip"
/usr/bin/ditto -x -k "$package" "$root/unpacked"
/usr/bin/codesign --verify --strict "$root/unpacked/Paneleter.app"
cmp "$root/artifacts/paneleter" "$root/unpacked/Paneleter.app/Contents/MacOS/paneleter"
cmp "$PANELETER_APP_DIR/Paneleter.app/Contents/Info.plist" "$root/unpacked/Paneleter.app/Contents/Info.plist"
if bash scripts/package-macos.sh "$root/artifacts/paneleter" "$root/dist" > "$root/package-again.log" 2>&1; then
  echo 'expected packaging to refuse an existing package' >&2
  exit 1
fi

bash scripts/install-macos.sh > "$root/install.log" 2>&1
app="$PANELETER_APP_DIR/Paneleter.app"
cli="$PANELETER_BIN_DIR/paneleter"
/usr/bin/codesign --verify --strict "$app"
"$cli" --version
export XDG_CONFIG_HOME="$root/config"
export XDG_STATE_HOME="$root/state"
"$cli" config init
"$cli" config check
# Opening the app, not running the command, starts Paneleter as a menu bar app.
[[ "$(/usr/bin/plutil -extract LSEnvironment.PANELETER_APP_LAUNCH raw -o - "$app/Contents/Info.plist")" == 1 ]]
[[ "$(/usr/bin/plutil -extract LSUIElement raw -o - "$app/Contents/Info.plist")" == true ]]
[[ "$(readlink "$cli")" == "$(cd -- "$app/Contents/MacOS" && pwd -P)/paneleter" ]]
cp "$XDG_CONFIG_HOME/paneleter/layouts.toml" "$root/layout.before"
"$cli" config init
cmp "$root/layout.before" "$XDG_CONFIG_HOME/paneleter/layouts.toml"

# Signing rejects missing explicit identities rather than silently changing signer.
if PANELETER_CODESIGN_IDENTITY='Paneleter missing identity for installation test' bash scripts/sign-macos.sh "$app" > "$root/missing-identity.log" 2>&1; then
  echo 'expected unavailable signing identity to fail' >&2
  exit 1
fi
if PANELETER_CODESIGN_IDENTITY='' bash scripts/sign-macos.sh "$app" > "$root/empty-identity.log" 2>&1; then
  echo 'expected empty explicit identity to fail' >&2
  exit 1
fi
(
  unset PANELETER_CODESIGN_IDENTITY
  APPLE_SIGNING_IDENTITY=- bash scripts/sign-macos.sh "$app" > "$root/apple-identity.log" 2>&1
)
/usr/bin/codesign --verify --strict "$app"

# Distinguish the prior signed app from a newly published replacement.
mkdir -p "$app/Contents/Resources"
printf 'previous signed app\n' > "$app/Contents/Resources/previous-install.txt"
/usr/bin/codesign --force --sign - "$app" > "$root/resign.log" 2>&1
mkdir "$root/fake-bin"
cat > "$root/fake-bin/mv" <<'WRAPPER'
#!/usr/bin/env bash
set -euo pipefail
source_arg=""
last_arg=""
for arg in "$@"; do source_arg="$last_arg"; last_arg="$arg"; done
if [[ "${PANELETER_TEST_PHASE:-}" == link_failure && "$source_arg" == */paneleter-link ]]; then exit 1; fi
/bin/mv "$@"
if [[ "${PANELETER_TEST_PHASE:-}" == before_publish && "$last_arg" == */previous.app ]]; then kill -TERM "$PPID"; fi
if [[ "${PANELETER_TEST_PHASE:-}" == after_publish && "$source_arg" == */.paneleter-install.*/Paneleter.app ]]; then kill -TERM "$PPID"; fi
if [[ "${PANELETER_TEST_PHASE:-}" == after_link && "$source_arg" == */paneleter-link ]]; then kill -TERM "$PPID"; fi
WRAPPER
chmod +x "$root/fake-bin/mv"
for phase in before_publish after_publish link_failure after_link; do
  printf 'checking interrupted update: %s\n' "$phase"
  if PATH="$root/fake-bin:$PATH" PANELETER_TEST_PHASE="$phase" bash scripts/install-macos.sh > "$root/$phase.log" 2>&1; then
    echo "expected interrupted installation to fail: $phase" >&2
    exit 1
  fi
  test -f "$app/Contents/Resources/previous-install.txt"
  /usr/bin/codesign --verify --strict "$app"
  "$cli" --version
done

# A failed first install must remove its own partial app and command link.
for phase in after_publish after_link; do
  printf 'checking interrupted first install: %s\n' "$phase"
  fresh_apps="$root/fresh-$phase-apps"
  fresh_bin="$root/fresh-$phase-bin"
  if PATH="$root/fake-bin:$PATH" PANELETER_TEST_PHASE="$phase" PANELETER_APP_DIR="$fresh_apps" PANELETER_BIN_DIR="$fresh_bin" bash scripts/install-macos.sh > "$root/fresh-$phase.log" 2>&1; then
    echo "expected interrupted first install to fail: $phase" >&2
    exit 1
  fi
  test ! -e "$fresh_apps/Paneleter.app"
  test ! -L "$fresh_bin/paneleter"
done

# A file installed by someone else must not become our CLI symlink.
rm "$cli"
printf 'existing user command\n' > "$cli"
cp "$cli" "$root/command.before"
if bash scripts/install-macos.sh > "$root/collision.log" 2>&1; then
  echo "expected existing-command protection to reject installation" >&2
  exit 1
fi
cmp "$root/command.before" "$cli"
printf 'macOS app install, preservation, interruption rollback: PASS\n'
