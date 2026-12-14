#!/usr/bin/env bash
# Render assets/macos/Paneleter.icns from the icon drawings. The detailed
# drawing loses its grid and cascade below 64 pixels, so the small sizes use
# the simplified one. The result is committed, so bundling needs no renderer.
set -euo pipefail
[[ "$(uname -s)" == Darwin ]] || { echo 'make-icon-macos requires macOS' >&2; exit 1; }
command -v resvg >/dev/null || { echo 'make-icon-macos requires resvg' >&2; exit 1; }
assets="$(cd -- "$(dirname -- "$0")/../assets/macos" && pwd)"
work="$(mktemp -d)"
trap 'rm -rf -- "$work"' EXIT
iconset="$work/Paneleter.iconset"
mkdir -- "$iconset"
render() {
  local pixels="$1" name="$2" source=icon.svg
  ((pixels < 64)) && source=icon-small.svg
  resvg --width "$pixels" --height "$pixels" "$assets/$source" "$iconset/$name.png"
}
for size in 16 32 128 256 512; do
  render "$size" "icon_${size}x${size}"
  render "$((size * 2))" "icon_${size}x${size}@2x"
done
iconutil --convert icns --output "$assets/Paneleter.icns" "$iconset"
