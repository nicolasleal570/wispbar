# Template for Casks/wispbar.rb in the shared tap (github.com/@OWNER@/homebrew-tap).
# scripts/release.sh fills in the version and checksum.
cask "wispbar" do
  version "@VERSION@"
  sha256 "@SHA256@"

  url "https://github.com/@REPO@/releases/download/v#{version}/Wispbar-#{version}.zip"
  name "Wispbar"
  desc "Keyboard-first launcher: apps, files, clipboard, snippets and windows from one line"
  homepage "https://github.com/@REPO@"

  # Wispbar updates itself (Settings › General › Updates); brew upgrade leaves it alone
  # unless asked with --greedy.
  auto_updates true
  depends_on macos: :monterey

  app "Wispbar.app"

  # Releases are signed with Wispbar's own certificate, not yet with an Apple Developer ID, so
  # Gatekeeper would refuse to open them. The first step removes the download quarantine from the
  # app just installed (drop it once releases are notarized); the second opens Wispbar, so setup
  # starts right after brew install.
  postflight_steps do
    run "/usr/bin/xattr",
        args:           ["-dr", "com.apple.quarantine", "{{appdir}}/Wispbar.app"],
        writable_paths: ["{{appdir}}/Wispbar.app"]
    run "/usr/bin/open", args: ["{{appdir}}/Wispbar.app"]
  end

  uninstall launchctl: "app.wispbar.launcher",
            quit:      "app.wispbar",
            delete:    "~/Library/LaunchAgents/app.wispbar.launcher.plist"

  zap trash: "~/Library/Application Support/Wispbar"

  caveats <<~TEXT
    Wispbar opens with ⌘Space. If Spotlight still answers it, turn Spotlight's shortcut off in
    System Settings › Keyboard › Keyboard Shortcuts › Spotlight; Wispbar's setup walks you through it.
  TEXT
end
