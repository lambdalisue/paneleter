#!/usr/bin/env bash
# Assemble and sign Paneleter.app around a built executable. The installer and
# the release package both go through here, so they publish the same bundle.
set -euo pipefail
[[ "$(uname -s)" == Darwin ]] || { echo 'bundle-macos requires macOS' >&2; exit 1; }
[[ $# == 2 ]] || { echo 'usage: scripts/bundle-macos.sh EXECUTABLE BUNDLE' >&2; exit 1; }
built_program="$1"
bundle="$2"
[[ ! -e "$bundle" && ! -L "$bundle" ]] || { printf 'refusing to replace an existing bundle: %s\n' "$bundle" >&2; exit 1; }
scripts="$(cd -- "$(dirname -- "$0")" && pwd)"
mkdir -p -- "$bundle/Contents/MacOS"
cp -- "$built_program" "$bundle/Contents/MacOS/paneleter"
chmod 755 "$bundle/Contents/MacOS/paneleter"
mkdir -p -- "$bundle/Contents/Resources"
cp -- "$scripts/../assets/macos/Paneleter.icns" "$bundle/Contents/Resources/Paneleter.icns"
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
<key>CFBundleIconFile</key><string>Paneleter</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>$app_version</string>
<key>CFBundleVersion</key><string>$app_version</string>
<key>LSUIElement</key><true/>
<key>LSEnvironment</key><dict><key>PANELETER_APP_LAUNCH</key><string>1</string></dict>
</dict></plist>
PLIST
/usr/bin/plutil -lint "$bundle/Contents/Info.plist"
bash "$scripts/sign-macos.sh" "$bundle"
