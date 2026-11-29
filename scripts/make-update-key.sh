#!/usr/bin/env bash
# Makes Wispbar's update key, once. The secret half stays in your login keychain
# ("Wispbar update signing key"); the public half goes to assets/update-public-key.txt and is
# built into every release, so installed copies accept only zips you signed.
#
#   scripts/make-update-key.sh
#
# Run it again on a new Mac only after moving the keychain item there: a new key would make
# every installed copy refuse your next update. Back the item up (Keychain Access › Export).
set -euo pipefail
cd "$(dirname "$0")/.."
[[ "$(uname)" == "Darwin" ]] || { echo "error: run this on a Mac" >&2; exit 1; }
cargo build --release
target/release/wispbar --update-keygen assets/update-public-key.txt
echo "Commit assets/update-public-key.txt; scripts/bundle.sh signs each release with the key."
