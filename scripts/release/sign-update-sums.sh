#!/usr/bin/env bash
# Signs a desktop release's checksum list for the apps' in-app updates:
# writes <list>.sig, the list's Ed25519 signature in base64, and fails closed
# unless DESKTOP_UPDATE_SIGNING_KEY and keys/desktop-update-ed25519.pem are both
# present, valid Ed25519 keys, match each other, and verify the signature.
# Usage: sign-update-sums.sh <SHA256SUMS file> <repository root>
set -euo pipefail

if [ "$#" -ne 2 ]; then
  echo "::error::Usage: sign-update-sums.sh <SHA256SUMS file> <repository root>" >&2
  exit 1
fi

sums="$1"
root="$2"
public="$root/keys/desktop-update-ed25519.pem"

if [ ! -s "$sums" ]; then
  echo "::error::Missing or empty checksum manifest: $sums" >&2
  exit 1
fi
if [ -z "${DESKTOP_UPDATE_SIGNING_KEY:-}" ]; then
  echo "::error::Missing required DESKTOP_UPDATE_SIGNING_KEY secret." >&2
  exit 1
fi
if [ ! -s "$public" ]; then
  echo "::error::Missing required public verification key at $public." >&2
  exit 1
fi
if ! openssl pkey -pubin -in "$public" -text -noout 2>/dev/null | grep -q "ED25519 Public-Key"; then
  echo "::error::Public key at $public is not a valid Ed25519 SPKI PEM key." >&2
  exit 1
fi

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
umask 077

key_file="$work/key.pem"
derived_pub="$work/derived.pub.pem"
expected_pub="$work/expected.pub.pem"
sig_bin="$work/sig.bin"
sig_b64="$work/sig.b64"

printf '%s\n' "$DESKTOP_UPDATE_SIGNING_KEY" > "$key_file"
chmod 600 "$key_file"

if ! openssl pkey -in "$key_file" -pubout -out "$derived_pub" >/dev/null 2>&1; then
  echo "::error::DESKTOP_UPDATE_SIGNING_KEY is not a valid Ed25519 private key." >&2
  exit 1
fi
tr -d '\r' < "$public" > "$expected_pub"
tr -d '\r' < "$derived_pub" > "$work/derived.norm.pem"
if ! cmp -s "$expected_pub" "$work/derived.norm.pem"; then
  echo "::error::DESKTOP_UPDATE_SIGNING_KEY does not match public key at $public." >&2
  exit 1
fi

openssl pkeyutl -sign -rawin -inkey "$key_file" -in "$sums" -out "$sig_bin"
openssl pkeyutl -verify -pubin -inkey "$public" -rawin -in "$sums" -sigfile "$sig_bin"
base64 -w0 "$sig_bin" > "$sig_b64"
test -s "$sig_b64"
mv -f "$sig_b64" "$sums.sig"
echo "Signed and verified $sums"
