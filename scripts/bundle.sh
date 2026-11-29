#!/usr/bin/env bash
# Builds Wispbar.app (universal: Apple silicon + Intel), signs it and zips it for a release.
#
#   scripts/bundle.sh            # build, sign with "Wispbar Self-Signed", zip into dist/
#   SIGN_IDENTITY="-" scripts/bundle.sh       # ad-hoc signature (local testing only)
#   ARCHS="aarch64" scripts/bundle.sh          # one architecture, faster
#
# Needs: Xcode command line tools (codesign, lipo, iconutil, ditto, plutil).
set -euo pipefail

cd "$(dirname "$0")/.."
ROOT=$(pwd)
APP_NAME="Wispbar"
BUNDLE_ID="app.wispbar"
BIN="wispbar"
SIGN_IDENTITY="${SIGN_IDENTITY:-Wispbar Self-Signed}"
ARCHS="${ARCHS:-aarch64 x86_64}"
MIN_MACOS="12.0"

VERSION=$(sed -n 's/^version *= *"\(.*\)"/\1/p' Cargo.toml | head -1)
BUILD=$(git rev-list --count HEAD 2>/dev/null || echo 1)
DIST="$ROOT/dist"
APP="$DIST/$APP_NAME.app"

say() { printf '\033[1;32m==>\033[0m %s\n' "$*"; }
die() { printf '\033[1;31merror:\033[0m %s\n' "$*" >&2; exit 1; }

[[ "$(uname)" == "Darwin" ]] || die "build the app on a Mac"
[[ -n "$VERSION" ]] || die "no version in Cargo.toml"
# the update key's public half is built into the app; without it, installed copies can't update
if [[ "$SIGN_IDENTITY" != "-" && -z "$(tr -d '[:space:]' < assets/update-public-key.txt)" ]]; then
  die "no update key yet — run scripts/make-update-key.sh once"
fi

say "Wispbar $VERSION (build $BUILD)"

# 1. binaries, one per architecture, joined into a universal one
binaries=()
for arch in $ARCHS; do
  target="$arch-apple-darwin"
  rustup target list --installed | grep -qx "$target" || rustup target add "$target"
  say "cargo build --release --target $target"
  MACOSX_DEPLOYMENT_TARGET="$MIN_MACOS" cargo build --release --target "$target"
  binaries+=("target/$target/release/$BIN")
done

rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
if [[ ${#binaries[@]} -gt 1 ]]; then
  lipo -create "${binaries[@]}" -output "$APP/Contents/MacOS/$BIN"
else
  cp "${binaries[0]}" "$APP/Contents/MacOS/$BIN"
fi

# 2. icon: small sizes are drawn on the pixel grid, the rest come from the 1024 px master
iconutil -c icns assets/icon/AppIcon.iconset -o "$APP/Contents/Resources/AppIcon.icns"

# 3. Info.plist — LSUIElement keeps Wispbar out of the Dock and the ⌘Tab switcher
cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>$APP_NAME</string>
  <key>CFBundleDisplayName</key><string>$APP_NAME</string>
  <key>CFBundleIdentifier</key><string>$BUNDLE_ID</string>
  <key>CFBundleExecutable</key><string>$BIN</string>
  <key>CFBundleIconFile</key><string>AppIcon</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$VERSION</string>
  <key>CFBundleVersion</key><string>$BUILD</string>
  <key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
  <key>LSMinimumSystemVersion</key><string>$MIN_MACOS</string>
  <key>LSUIElement</key><true/>
  <key>LSApplicationCategoryType</key><string>public.app-category.productivity</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSHumanReadableCopyright</key><string>© $(date +%Y) Nicolás Leal</string>
</dict>
</plist>
PLIST
plutil -lint "$APP/Contents/Info.plist" >/dev/null
printf 'APPL????' > "$APP/Contents/PkgInfo"

# 4. signature: the same identity on every release keeps Accessibility and Files & Folders
#    granted across updates (an ad-hoc signature changes every build)
if [[ "$SIGN_IDENTITY" != "-" ]] && ! security find-identity -v -p codesigning | grep -q "$SIGN_IDENTITY"; then
  die "no signing identity \"$SIGN_IDENTITY\" — run scripts/make-signing-cert.sh once, or SIGN_IDENTITY=- for ad-hoc"
fi
say "codesign ($SIGN_IDENTITY)"
codesign --force --options runtime --timestamp=none --identifier "$BUNDLE_ID" --sign "$SIGN_IDENTITY" "$APP"
codesign --verify --strict --verbose=1 "$APP"

# 5. zip for GitHub Releases, and its checksum for the Homebrew cask
ZIP="$DIST/$APP_NAME-$VERSION.zip"
rm -f "$ZIP"
ditto -c -k --sequesterRsrc --keepParent "$APP" "$ZIP"
SHA=$(shasum -a 256 "$ZIP" | cut -d' ' -f1)
echo "$SHA" > "$ZIP.sha256"

# 6. update signature: installed copies only accept a zip signed with the release key (in your keychain)
if [[ "$SIGN_IDENTITY" != "-" ]]; then
  say "update signature"
  "$APP/Contents/MacOS/$BIN" --update-sign "$ZIP"
fi

say "done"
echo "  app:    $APP"
echo "  zip:    $ZIP"
echo "  sha256: $SHA"
[[ -f "$ZIP.sig" ]] && echo "  sig:    $ZIP.sig"
