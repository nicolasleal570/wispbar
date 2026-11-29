# Releasing Wispbar

Wispbar ships as a zip on GitHub Releases, installed through its own Homebrew tap:

```
brew install nicolasleal570/tap/wispbar
```

## Once

1. `scripts/make-signing-cert.sh` — creates the **Wispbar Self-Signed** certificate in your login
   keychain. Back it up (Keychain Access › right-click › Export, as .p12). Every release must be
   signed with this same certificate, or users lose Accessibility and Files & Folders on update.
2. The app's GitHub repository must publish public releases, so Homebrew can download the zip.
   Its cask lives in the shared tap **nicolasleal570/homebrew-tap** (public, one tap for all apps).
3. `brew install gh && gh auth login`, and have the tap cloned next to this repo at `../homebrew-tap`.

## Every release

1. Bump `version` in `Cargo.toml`, commit.
2. `scripts/bundle.sh` — builds a universal `dist/Wispbar.app`, signs it, zips it and prints the sha256.
3. Open `dist/Wispbar.app` and check it once.
4. `scripts/release.sh` — tags, publishes the release and updates `Casks/wispbar.rb` in the tap.
   It asks before each public step.

## Later, with an Apple Developer ID

Sign with the Developer ID identity, notarize (`xcrun notarytool submit … --wait` and
`xcrun stapler staple`), remove the cask's `postflight` that strips the quarantine, and propose
the cask to homebrew/cask. Users grant the permissions once more after that switch.
