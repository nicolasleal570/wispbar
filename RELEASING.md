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
4. `scripts/make-update-key.sh` — creates the update key. Its secret half goes to your login keychain
   (**Wispbar update signing key**, back it up too); its public half is written to
   `assets/update-public-key.txt`. Commit that file. Installed copies only accept updates signed
   with this key, so never make a second one.

## Every release

1. Bump `version` in `Cargo.toml`, commit.
2. `scripts/bundle.sh` — builds a universal `dist/Wispbar.app`, signs it, zips it, writes the
   sha256 and the update signature (`.zip.sig`).
3. Open `dist/Wispbar.app` and check it once.
4. `scripts/release.sh` — tags, publishes the release (zip + `.sig`) and updates `Casks/wispbar.rb`
   in the tap. It asks before each public step.

## How updates reach people

Wispbar asks GitHub for the latest release shortly after it opens and every six hours
(Settings › General › Updates). A newer version shows as **Update Wispbar to X** at the top of
the line and in Settings. Installing downloads the zip, checks its signature against the key built
into the running app, checks the new app is signed by the same certificate, swaps it in place and
reopens. The cask says `auto_updates true`, so `brew upgrade` leaves Wispbar alone unless
`--greedy`.

## Later, with an Apple Developer ID

Sign with the Developer ID identity, notarize (`xcrun notarytool submit … --wait` and
`xcrun stapler staple`), remove the cask's `postflight` that strips the quarantine, and propose
the cask to homebrew/cask. Users grant the permissions once more after that switch.
