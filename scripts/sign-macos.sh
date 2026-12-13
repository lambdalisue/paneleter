#!/usr/bin/env bash
# Keep release and local app builds under the same shared signing identity.
set -euo pipefail
[[ "$(uname -s)" == Darwin ]] || { echo 'macOS signing requires macOS' >&2; exit 1; }
[[ $# == 1 ]] || { echo 'usage: scripts/sign-macos.sh BUNDLE' >&2; exit 1; }
identity="${PANELETER_CODESIGN_IDENTITY-${APPLE_SIGNING_IDENTITY-lambdalisue Release}}"
[[ -n "$identity" ]] || { echo 'An explicitly selected signing identity must not be empty' >&2; exit 1; }
if [[ "$identity" == - ]]; then
  echo 'Using explicit ad-hoc signing; updates may require Accessibility permission again' >&2
fi
/usr/bin/codesign --force --sign "$identity" "$1"
/usr/bin/codesign --verify --strict "$1"
