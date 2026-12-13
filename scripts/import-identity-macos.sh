#!/usr/bin/env bash
# Import the existing shared certificate; never generate a replacement identity.
set -euo pipefail
umask 077
[[ "$(uname -s)" == Darwin ]] || { echo 'macOS identity import requires macOS' >&2; exit 1; }
[[ $# -le 1 ]] || { echo 'usage: MACOS_SIGNING_P12=... MACOS_SIGNING_PASSWORD=... scripts/import-identity-macos.sh [KEYCHAIN]' >&2; exit 1; }
: "${MACOS_SIGNING_P12:?set MACOS_SIGNING_P12 from the shared signing secret}"
: "${MACOS_SIGNING_PASSWORD?set MACOS_SIGNING_PASSWORD from the shared signing secret}"
name='lambdalisue Release'
keychain="${1:-$HOME/Library/Keychains/login.keychain-db}"
work="$(mktemp -d "${TMPDIR:-/tmp}/paneleter-import-identity.XXXXXX")"
trap 'rm -rf -- "$work"' EXIT
trap 'exit 130' INT
trap 'exit 143' TERM
printf '%s' "$MACOS_SIGNING_P12" | /usr/bin/base64 -D > "$work/identity.p12"
printf '%s' "$MACOS_SIGNING_PASSWORD" > "$work/password"
/usr/bin/openssl pkcs12 -in "$work/identity.p12" -passin "file:$work/password" -clcerts -nokeys -out "$work/certificate.pem" 2>/dev/null
if ! /usr/bin/openssl x509 -in "$work/certificate.pem" -noout -subject -nameopt multiline | /usr/bin/grep -Eq 'commonName[[:space:]]*=[[:space:]]*lambdalisue Release[[:space:]]*$'; then
  echo 'The supplied certificate is not the shared lambdalisue Release identity' >&2
  exit 1
fi
/usr/bin/openssl x509 -in "$work/certificate.pem" -checkend 0 -noout > /dev/null
fingerprint="$(/usr/bin/openssl x509 -in "$work/certificate.pem" -noout -fingerprint -sha1 | /usr/bin/tr -d ':' | /usr/bin/cut -d= -f2)"
if /usr/bin/security find-identity -p codesigning "$keychain" | /usr/bin/grep -Fq "$fingerprint"; then
  printf 'Shared signing identity is already available: %s\n' "$name"
  exit 0
fi
if /usr/bin/security find-certificate -c "$name" -p "$keychain" > "$work/existing.pem" 2>/dev/null; then
  existing_fingerprint="$(/usr/bin/openssl x509 -in "$work/existing.pem" -noout -fingerprint -sha1 | /usr/bin/tr -d ':' | /usr/bin/cut -d= -f2)"
  if [[ "$existing_fingerprint" != "$fingerprint" ]]; then
    echo 'A different certificate with the shared name exists; review it in Keychain Access before importing' >&2
    exit 1
  fi
fi
/usr/bin/security import "$work/identity.p12" -k "$keychain" -P "$MACOS_SIGNING_PASSWORD" -x -T /usr/bin/codesign >/dev/null
printf 'Imported shared signing identity: %s\n' "$name"
