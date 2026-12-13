#!/usr/bin/env bash
# Package Paneleter.app, as the installer would publish it, into the zip a
# release attaches. ditto keeps the signature and extended attributes that a
# plain zip would drop.
set -euo pipefail
umask 022
[[ "$(uname -s)" == Darwin ]] || { echo 'package-macos requires macOS' >&2; exit 1; }
[[ $# == 2 ]] || { echo 'usage: scripts/package-macos.sh EXECUTABLE OUTPUT_DIR' >&2; exit 1; }
scripts="$(cd -- "$(dirname -- "$0")" && pwd)"
built_program="$1"
output="$2"
read -r _ version < <("$built_program" --version)
package_name="paneleter-$version-macos-$(uname -m).zip"
mkdir -p -- "$output"
package="$(cd -- "$output" && pwd -P)/$package_name"
[[ ! -e "$package" ]] || { printf 'refusing to replace an existing package: %s\n' "$package" >&2; exit 1; }
work="$(mktemp -d "${TMPDIR:-/tmp}/paneleter-package.XXXXXX")"
trap 'rm -rf -- "$work"' EXIT
bash "$scripts/bundle-macos.sh" "$built_program" "$work/Paneleter.app"
/usr/bin/ditto -c -k --keepParent "$work/Paneleter.app" "$package"
printf '%s\n' "$package"
