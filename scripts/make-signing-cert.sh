#!/usr/bin/env bash
# Creates "Wispbar Self-Signed", a code-signing certificate in your login keychain. Run it once.
#
# Until there's an Apple Developer ID, every release is signed with this certificate. macOS ties
# Accessibility and Files & Folders to the signature, so the same certificate on every version is
# what keeps those permissions after an update. Back it up (Keychain Access › export as .p12):
# a new certificate means everyone grants the permissions again.
set -euo pipefail

NAME="${1:-Wispbar Self-Signed}"
KEYCHAIN="$HOME/Library/Keychains/login.keychain-db"
DAYS=3650

[[ "$(uname)" == "Darwin" ]] || { echo "run this on a Mac" >&2; exit 1; }
if security find-identity -v -p codesigning | grep -q "$NAME"; then
  echo "\"$NAME\" already exists:"
  security find-identity -v -p codesigning | grep "$NAME"
  exit 0
fi

TMP=$(mktemp -d)
trap 'rm -rf "$TMP"' EXIT
cat > "$TMP/cert.cnf" <<CNF
[req]
distinguished_name = dn
prompt = no
x509_extensions = ext
[dn]
CN = $NAME
[ext]
basicConstraints = critical, CA:false
keyUsage = critical, digitalSignature
extendedKeyUsage = critical, codeSigning
CNF

openssl req -x509 -newkey rsa:2048 -nodes -days "$DAYS" -config "$TMP/cert.cnf" \
  -keyout "$TMP/key.pem" -out "$TMP/cert.pem" 2>/dev/null
# a throwaway password: the .p12 only lives long enough to be imported
PASS=$(openssl rand -hex 16)
openssl pkcs12 -export -legacy -inkey "$TMP/key.pem" -in "$TMP/cert.pem" -name "$NAME" \
  -out "$TMP/cert.p12" -passout "pass:$PASS" 2>/dev/null \
  || openssl pkcs12 -export -inkey "$TMP/key.pem" -in "$TMP/cert.pem" -name "$NAME" -out "$TMP/cert.p12" -passout "pass:$PASS"

security import "$TMP/cert.p12" -k "$KEYCHAIN" -P "$PASS" -T /usr/bin/codesign
echo "Trusting it for code signing — macOS asks for your password once."
security add-trusted-cert -r trustRoot -p codeSign -k "$KEYCHAIN" "$TMP/cert.pem"

security find-identity -v -p codesigning | grep "$NAME"
echo "Ready. scripts/bundle.sh signs with \"$NAME\"."
