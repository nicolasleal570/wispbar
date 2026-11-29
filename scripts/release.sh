#!/usr/bin/env bash
# Publishes the zip from scripts/bundle.sh on GitHub Releases and points the Homebrew cask at it.
#
#   scripts/release.sh
#   REPO=owner/wispbar TAP_DIR=../homebrew-tap scripts/release.sh
#
# Needs: gh (logged in), and the tap repository cloned at $TAP_DIR. Asks before anything public.
set -euo pipefail

cd "$(dirname "$0")/.."
REPO="${REPO:-nicolasleal570/wispbar}"
OWNER="${REPO%%/*}"
# the shared tap (github.com/<owner>/homebrew-tap) that holds the casks of every app
TAP_DIR="${TAP_DIR:-../homebrew-tap}"

VERSION=$(sed -n 's/^version *= *"\(.*\)"/\1/p' Cargo.toml | head -1)
TAG="v$VERSION"
ZIP="dist/Wispbar-$VERSION.zip"

say() { printf '\033[1;32m==>\033[0m %s\n' "$*"; }
die() { printf '\033[1;31merror:\033[0m %s\n' "$*" >&2; exit 1; }
ask() { read -r -p "$1 [y/N] " a; [[ "$a" == "y" || "$a" == "Y" ]]; }

command -v gh >/dev/null || die "install the GitHub CLI: brew install gh"
gh auth status >/dev/null 2>&1 || die "log in first: gh auth login"
[[ -d "$TAP_DIR/.git" ]] || die "clone the tap first: gh repo clone $OWNER/homebrew-tap $TAP_DIR"
[[ -z "$(git status --porcelain --untracked-files=no)" ]] || die "commit or stash your changes first"

[[ -f "$ZIP" ]] || scripts/bundle.sh
SHA=$(cat "$ZIP.sha256")
[[ -f "$ZIP.sig" ]] || die "$ZIP has no update signature — rebuild with scripts/bundle.sh"

say "Wispbar $VERSION → $REPO ($TAG)"
echo "  zip:    $ZIP"
echo "  sha256: $SHA"
ask "Publish the release on GitHub?" || exit 1

if ! git rev-parse "$TAG" >/dev/null 2>&1; then
  git tag -a "$TAG" -m "Wispbar $VERSION"
fi
git push origin "$TAG"
gh release create "$TAG" "$ZIP" "$ZIP.sig" --repo "$REPO" --title "Wispbar $VERSION" --generate-notes

say "Updating the cask in $TAP_DIR"
mkdir -p "$TAP_DIR/Casks"
sed -e '/^# Template for /d' -e '/^# scripts\/release.sh fills/d' \
  -e "s|@VERSION@|$VERSION|g" -e "s|@SHA256@|$SHA|g" -e "s|@REPO@|$REPO|g" -e "s|@OWNER@|$OWNER|g" \
  packaging/homebrew/wispbar.rb > "$TAP_DIR/Casks/wispbar.rb"
(
  cd "$TAP_DIR"
  git add Casks/wispbar.rb
  git commit -m "wispbar $VERSION"
  git --no-pager show --stat HEAD
)
if ask "Push the cask so brew users get $VERSION?"; then
  (cd "$TAP_DIR" && git push)
fi

say "done — install with: brew install $OWNER/tap/wispbar"
