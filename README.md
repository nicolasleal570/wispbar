<div align="center">

# Wispbar

**The keyboard-first launcher for macOS.**
Open apps and files, search your clipboard history, paste snippets, snap windows, find emoji and do quick math, all from one line.

[![Latest release](https://img.shields.io/github/v/release/nicolasleal570/wispbar?label=release&color=C5F06A&labelColor=101113)](https://github.com/nicolasleal570/wispbar/releases/latest)
[![macOS 12+](https://img.shields.io/badge/macOS-12%2B-C5F06A?labelColor=101113&logo=apple&logoColor=white)](#requirements)
[![Homebrew](https://img.shields.io/badge/brew-nicolasleal570%2Ftap%2Fwispbar-C5F06A?labelColor=101113&logo=homebrew&logoColor=white)](#install)
[![Built with Rust](https://img.shields.io/badge/built%20with-Rust-C5F06A?labelColor=101113&logo=rust&logoColor=white)](#build-from-source)
[![MIT License](https://img.shields.io/badge/license-MIT-C5F06A?labelColor=101113)](LICENSE)

<img src="assets/readme/social-preview.png" width="860" alt="Wispbar, a keyboard-first launcher for macOS, showing its search line with suggestions and commands">

</div>

Wispbar is a fast, native, open-source **launcher for macOS**, a lightweight alternative to **Spotlight**, **Raycast** and **Alfred**. Press <kbd>⌘</kbd> <kbd>Space</kbd>, type a few letters, press <kbd>↵</kbd>. It brings together tools you would otherwise install one by one:

- **App launcher and file search**: apps, folders and files in Desktop, Documents and Downloads
- **Clipboard history manager**: everything you copy, searchable, with previews
- **Text snippets**: reusable text with keywords and placeholders like `{date}` and `{clipboard}`
- **Window management**: 60 layouts (halves, thirds, quarters, sixths, maximize) on your own shortcuts
- **Emoji & symbols picker**
- **Quicklinks**: open URLs and folders, with arguments
- **Notes**: quick plain-text notes
- **Calculator and unit converter**: math, percentages, units, `rem` to `px`, work days to hours

It runs in the background with no Dock icon, needs no account, and keeps your data on your Mac.

## Contents

- [Install](#install)
- [Features](#features)
- [Keyboard shortcuts](#keyboard-shortcuts)
- [Permissions and privacy](#permissions-and-privacy)
- [Updates](#updates)
- [Requirements](#requirements)
- [Build from source](#build-from-source)
- [FAQ](#faq)
- [License](#license)

## Install

With [Homebrew](https://brew.sh):

```sh
brew install nicolasleal570/tap/wispbar
open -a Wispbar
```

The first launch walks you through setup: your shortcut, the modules you want, and the two macOS permissions Wispbar needs.

To install by hand, download `Wispbar-<version>.zip` from the [latest release](https://github.com/nicolasleal570/wispbar/releases/latest), unzip it and move `Wispbar.app` to `/Applications`.

> **Using ⌘Space?** macOS gives it to Spotlight. Turn Spotlight's shortcut off in **System Settings › Keyboard › Keyboard Shortcuts › Spotlight**, or pick another shortcut for Wispbar during setup.

## Features

### One line for apps, files and commands

Start typing and Wispbar ranks apps, files, folders, commands, snippets and quicklinks together. Results you open often rise to the top (frecency ranking), and a typo still finds what you meant.

Every module also has a short **alias**. Type `cb` and press <kbd>⇥</kbd> to search only the clipboard, `w` for windows, `sn` for snippets.

<img src="assets/readme/root.png" width="720" alt="Wispbar search line with suggested commands, aliases and keyboard shortcuts">

### Clipboard history

Everything you copy, in order, searchable. <kbd>↵</kbd> pastes the entry into the app you were using, and <kbd>Space</kbd> shows it in full. Colors show a swatch, links and code get their own icon. Copies that password managers mark as private are never kept. You choose how long history lasts, from a day to forever.

<img src="assets/readme/clipboard.png" width="720" alt="Clipboard history manager for macOS with text, color, code and link entries">

### Window management

60 layouts for the window in front: halves, thirds, two-thirds, quarters, fourths, sixths, center, maximize, almost maximize, reasonable size, make larger or smaller, and restore. Repeat a half to cycle through ½ → ⅔ → ⅓. Press <kbd>⌘</kbd> <kbd>R</kbd> on any layout to give it a system-wide shortcut. Gaps between windows and screen edges are adjustable.

<img src="assets/readme/windows.png" width="720" alt="Window management layouts in Wispbar with a preview of Left Half">

### Snippets

Save text you type often and paste it from the line. Give a snippet a keyword like `!bye` and typing it brings that snippet to the top. Snippets can include placeholders:

| Placeholder | Becomes |
| --- | --- |
| `{clipboard}` | What you copied last |
| `{cursor}` | Where the cursor lands after pasting |
| `{date}` / `{time}` | Today's date, the current time |
| `{uuid}` | A new UUID |
| `{argument name="…"}` | Text you type when you use the snippet |
| `{snippet name="…"}` | Another snippet |

### Calculator and unit converter

Type math or a conversion straight into the line and copy the answer with <kbd>↵</kbd>: `100 + 15%`, `2^10`, `5 km in miles`, `100 c to f`, `24rem in px`, `3 workdays in hours`, `12 gb in gib`. Pixels per rem and hours per work day are configurable.

<img src="assets/readme/calc.png" width="720" alt="Wispbar calculator converting 3 workdays into 24 hours">

### Quicklinks, notes and emoji

- **Quicklinks** open a URL or folder. Add `{query}` or `{argument name="…"}` and what you type after the name fills it in, like a search on any site.
- **Notes** are plain text, created with <kbd>⌘</kbd> <kbd>N</kbd> and searchable from the line.
- **Emoji & Symbols** is a searchable grid; <kbd>⌥</kbd> <kbd>1</kbd>–<kbd>9</kbd> jumps between categories.

## Keyboard shortcuts

Wispbar is built for the keyboard. Every system-wide shortcut can be changed in **Settings › Shortcuts**.

| Shortcut | Action |
| --- | --- |
| <kbd>⌘</kbd> <kbd>Space</kbd> | Show or hide Wispbar |
| <kbd>⌥</kbd> <kbd>⌘</kbd> <kbd>V</kbd> | Open clipboard history |
| <kbd>⌃</kbd> <kbd>⌘</kbd> <kbd>Space</kbd> | Open emoji & symbols |
| <kbd>↑</kbd> <kbd>↓</kbd> or <kbd>⌃</kbd> <kbd>J</kbd> <kbd>⌃</kbd> <kbd>K</kbd> | Move through results (Vim-style; <kbd>⌃</kbd> <kbd>N</kbd> <kbd>⌃</kbd> <kbd>P</kbd> also work) |
| <kbd>↵</kbd> | Open, paste or apply the selected result |
| <kbd>⌘</kbd> <kbd>K</kbd> | All actions for the selected result |
| <kbd>⇥</kbd> | Scope the line to a module (after its alias) |
| <kbd>Space</kbd> | Expand the selected entry |
| <kbd>⌘</kbd> <kbd>E</kbd> | Edit the selected snippet or quicklink |
| <kbd>⌃</kbd> <kbd>X</kbd> | Delete the selected entry |
| <kbd>⌘</kbd> <kbd>N</kbd> | New note, snippet or quicklink |
| <kbd>⌘</kbd> <kbd>R</kbd> | Record a shortcut for a window layout |
| <kbd>⌘</kbd> <kbd>,</kbd> | Settings |
| <kbd>esc</kbd> | Back, then hide |

## Permissions and privacy

Wispbar asks for two macOS permissions during setup, and says what each is for:

| Permission | Used for |
| --- | --- |
| **Accessibility** | Moving and resizing other apps' windows, and pasting into the app in front |
| **Files & Folders** | Searching file names in Desktop, Documents and Downloads |

Your clipboard history, snippets, notes and settings stay in `~/Library/Application Support/Wispbar` on your Mac. Wispbar has no account, no analytics and no telemetry. The only request it makes on its own is a check for new versions on GitHub Releases, which you can turn off in **Settings › General**.

## Updates

Wispbar checks for new versions every few hours and shows **Update Wispbar** at the top of the line when one is ready. It installs and reopens in seconds, without asking for permissions again. Every update is verified before it is installed: the download must carry Wispbar's Ed25519 signature and the app inside must be signed by the same certificate as the one you are running.

Installed with Homebrew? `brew upgrade --greedy wispbar` works too.

## Requirements

- macOS 12 Monterey or later
- Apple silicon or Intel (universal binary)

## Build from source

You need [Rust](https://rustup.rs) and the Xcode Command Line Tools.

```sh
git clone https://github.com/nicolasleal570/wispbar.git
cd wispbar
cargo run --release        # run it from the terminal
cargo test                 # the test suite
scripts/bundle.sh          # build Wispbar.app (universal) into dist/
```

`scripts/bundle.sh` signs with the *Wispbar Self-Signed* certificate; use `SIGN_IDENTITY=- scripts/bundle.sh` for a local ad-hoc build. [RELEASING.md](RELEASING.md) covers signing, releases and the Homebrew cask.

Wispbar is written in Rust with [egui](https://github.com/emilk/egui) for the interface and [objc2](https://github.com/madsmtm/objc2) for AppKit, the Accessibility API and the pasteboard.

## FAQ

**Is Wispbar free?**
Yes. It's free and open source under the [MIT License](LICENSE).

**Can Wispbar replace Spotlight?**
For opening apps and files, yes: give Wispbar <kbd>⌘</kbd> <kbd>Space</kbd> and turn off Spotlight's shortcut. Wispbar searches file names, not file contents.

**How is it different from Raycast or Alfred?**
Wispbar keeps to the everyday tools (launcher, clipboard history, snippets, window management, emoji, calculator) in one small native app, with no account, extensions store or subscription.

**Do I still need Rectangle or a separate clipboard manager?**
Not for the basics. Wispbar covers window snapping layouts and clipboard history itself.

**Why does macOS say it can't check Wispbar for malicious software?**
Releases are signed with Wispbar's own certificate and are not yet notarized by Apple. The Homebrew cask removes the download quarantine for you. If you downloaded the zip by hand, open it once, then click **Open Anyway** in **System Settings › Privacy & Security**.

**How do I uninstall it?**
`brew uninstall --zap wispbar` removes the app and its data. Without Homebrew, quit Wispbar from the menu bar, delete `/Applications/Wispbar.app` and `~/Library/Application Support/Wispbar`.

## License

Wispbar is open source under the [MIT License](LICENSE). Use it, change it and share it; keep the copyright notice.
