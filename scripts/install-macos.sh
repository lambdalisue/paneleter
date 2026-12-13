#!/usr/bin/env bash
set -euo pipefail

if [[ "$(uname -s)" != Darwin ]]; then
  echo "install-macos requires macOS" >&2
  exit 1
fi
if [[ $# != 0 ]]; then
  echo "usage: PANELETER_APP_DIR=... PANELETER_BIN_DIR=... PANELETER_CODESIGN_IDENTITY=... scripts/install-macos.sh" >&2
  exit 1
fi
cd -- "$(dirname -- "$0")/.."
build_output="$(mktemp "${TMPDIR:-/tmp}/paneleter-build.XXXXXX")"
trap 'rm -f -- "$build_output"' EXIT
cargo build --release --locked -p paneleter --message-format=json-render-diagnostics > "$build_output"
built_program=""
while IFS= read -r message; do
  artifact_name="$(printf '%s' "$message" | /usr/bin/plutil -extract target.name raw -o - - 2>/dev/null || true)"
  if [[ "$artifact_name" == paneleter ]]; then
    built_program="$(printf '%s' "$message" | /usr/bin/plutil -extract executable raw -o - -)"
  fi
done < "$build_output"
rm -f -- "$build_output"
trap - EXIT
if [[ ! -f "$built_program" ]]; then
  echo "cargo did not report the paneleter executable" >&2
  exit 1
fi

app_parent="${PANELETER_APP_DIR:-$HOME/Applications}"
bin_parent="${PANELETER_BIN_DIR:-$HOME/.local/bin}"
mkdir -p -- "$app_parent" "$bin_parent"
app_parent="$(cd -- "$app_parent" && pwd -P)"
bin_parent="$(cd -- "$bin_parent" && pwd -P)"
app_path="$app_parent/Paneleter.app"
link_path="$bin_parent/paneleter"
program_path="$app_path/Contents/MacOS/paneleter"
if [[ -e "$app_path" || -L "$app_path" ]]; then
  existing_id="$(/usr/bin/plutil -extract CFBundleIdentifier raw -o - "$app_path/Contents/Info.plist" 2>/dev/null || true)"
  if [[ "$existing_id" != io.github.lambdalisue.paneleter ]]; then
    echo "refusing to replace an unrelated app: $app_path" >&2
    exit 1
  fi
fi
if [[ -e "$link_path" || -L "$link_path" ]]; then
  if [[ ! -L "$link_path" || "$(readlink "$link_path")" != "$program_path" ]]; then
    echo "refusing to replace an existing command: $link_path" >&2
    exit 1
  fi
fi
staging="$(mktemp -d "$app_parent/.paneleter-install.XXXXXX")"
bundle="$staging/Paneleter.app"
install_complete=false
publication_started=false
link_existed=false
if [[ -L "$link_path" ]]; then link_existed=true; fi
cleanup() {
  local install_status=$?
  if [[ "$install_complete" != true ]]; then
    if [[ "$publication_started" == true && ! -e "$bundle" && -e "$app_path" ]]; then
      if ! mv -- "$app_path" "$staging/incomplete.app"; then
        printf 'Could not withdraw incomplete app; previous app retained at %s\n' "$staging/previous.app" >&2
        return 1
      fi
    fi
    if [[ -e "$staging/previous.app" || -L "$staging/previous.app" ]]; then
      if [[ -e "$app_path" || -L "$app_path" ]] || ! mv -- "$staging/previous.app" "$app_path"; then
        printf 'Previous app retained at %s\n' "$staging/previous.app" >&2
        return 1
      fi
    fi
    if [[ "$link_existed" == false && -L "$link_path" && "$(readlink "$link_path")" == "$program_path" ]]; then
      rm -- "$link_path"
    fi
  fi
  rm -rf -- "$staging"
  return "$install_status"
}
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM
mkdir -p -- "$bundle/Contents/MacOS"
cp -- "$built_program" "$bundle/Contents/MacOS/paneleter"
chmod 755 "$bundle/Contents/MacOS/paneleter"
read -r app_command app_version < <("$bundle/Contents/MacOS/paneleter" --version)
app_version="${app_version%%[-+]*}"
cat > "$bundle/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>io.github.lambdalisue.paneleter</string>
<key>CFBundleName</key><string>Paneleter</string>
<key>CFBundleDisplayName</key><string>Paneleter</string>
<key>CFBundleExecutable</key><string>paneleter</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>$app_version</string>
<key>CFBundleVersion</key><string>$app_version</string>
<key>LSUIElement</key><true/>
<key>LSEnvironment</key><dict><key>PANELETER_APP_LAUNCH</key><string>1</string></dict>
</dict></plist>
PLIST
/usr/bin/plutil -lint "$bundle/Contents/Info.plist"
/usr/bin/codesign --force --sign "${PANELETER_CODESIGN_IDENTITY:--}" "$bundle"
/usr/bin/codesign --verify --strict "$bundle"
if [[ -e "$app_path" || -L "$app_path" ]]; then mv -- "$app_path" "$staging/previous.app"; fi
publication_started=true
mv -- "$bundle" "$app_path"
ln -s -- "$program_path" "$staging/paneleter-link"
mv -f -- "$staging/paneleter-link" "$link_path"
install_complete=true
printf 'Installed %s\nCLI: %s\n' "$app_path" "$link_path"
printf 'Next: %s config init\n      %s config check\n      %s service install\n' "$link_path" "$link_path" "$link_path"
