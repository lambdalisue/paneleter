#!/usr/bin/env bash
set -euo pipefail
[[ "$(uname -s)" == Darwin ]] || exit 0
umask 077
cd -- "$(dirname -- "$0")/.."
root=$(mktemp -d "${TMPDIR:-/tmp}/paneleter-identity-check.XXXXXX")
keychain="$root/test.keychain-db"
cleanup() {
  /usr/bin/security delete-keychain "$keychain" >/dev/null 2>&1 || true
  rm -rf -- "$root"
}
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM
password=$(/usr/bin/openssl rand -hex 24)
/usr/bin/security create-keychain -p "$password" "$keychain"
/usr/bin/security unlock-keychain -p "$password" "$keychain"
cat > "$root/certificate.cnf" <<'CONFIG'
[req]
distinguished_name=subject
x509_extensions=extensions
prompt=no
[subject]
CN=lambdalisue Release
[extensions]
basicConstraints=critical,CA:FALSE
keyUsage=critical,digitalSignature
extendedKeyUsage=codeSigning
CONFIG
# Synthetic fixtures stay inside this isolated keychain and are never trusted.
for variant in first conflicting; do
  /usr/bin/openssl req -x509 -newkey rsa:2048 -nodes -days 1 -config "$root/certificate.cnf" -keyout "$root/$variant.key" -out "$root/$variant.pem" >/dev/null 2>&1
  /usr/bin/openssl pkcs12 -export -inkey "$root/$variant.key" -in "$root/$variant.pem" -out "$root/$variant.p12" -passout "pass:$password"
done
/usr/bin/security import "$root/first.pem" -k "$keychain" >/dev/null
export MACOS_SIGNING_PASSWORD="$password"
export MACOS_SIGNING_P12=$(/usr/bin/base64 -i "$root/first.p12")
if ! /bin/bash scripts/import-identity-macos.sh "$keychain" > "$root/repair.log" 2>&1; then
  cat "$root/repair.log" >&2
  exit 1
fi
/bin/bash scripts/import-identity-macos.sh "$keychain" > "$root/repeated.log" 2>&1
/usr/bin/grep -q 'already available' "$root/repeated.log"
export MACOS_SIGNING_P12=$(/usr/bin/base64 -i "$root/conflicting.p12")
if /bin/bash scripts/import-identity-macos.sh "$keychain" > "$root/conflicting.log" 2>&1; then
  echo 'expected a different certificate under the shared name to be rejected' >&2
  exit 1
fi
/usr/bin/grep -q 'different certificate' "$root/conflicting.log"
printf 'Shared identity repair, reuse, and conflicting-certificate protection: PASS\n'
