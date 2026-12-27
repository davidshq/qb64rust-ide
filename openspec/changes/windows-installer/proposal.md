# Proposal

## Why

The IDE's everyday window is finished, but nobody can install it: there is no release, and the trial installer
carries QB64Rust 0.9.0, which lacks the help's origins, the colors and the fixes for folders with a space. This is
step 2 of study 01 (`docs\studies\01-the-ide.md` §8): a first release that a person can download, install and trust.

## What Changes

- **The installer carries QB64Rust 0.11.0**: its compiler, its C++ toolchain, its reference and its guide. 0.11.0 is
  released before this change is applied. One file names the version, for the installer and for the IDE.
- **The installer asks where to install**, and refuses a folder in which the C++ toolchain cannot build.
- **An install over an older version closes a running IDE first.** Unsaved text comes back at the next start.
- **A `.bas` file can be opened from Windows**: the IDE is in "Open with", and a box in the installer, off by default,
  makes it the program that opens `.bas` files. A file opens in the IDE that is already running.
- **Help, Check the Installation**: the compiler, the toolchain, the language server, the help and a small build, each
  with what to do when it fails.
- **Help, Check for a New Version**: asks GitHub when the user chooses it, and at no other time.
- **The first release on GitHub**, version 0.1.0 unless the user names another. A workflow builds it from a tag, with
  the licenses of everything inside and a changelog.

Not in this change: signing, updating the IDE by itself, a check for a new version at the start, installers for Linux and
macOS (step 8), and a page on the QB64Rust website.

## Capabilities

### New Capabilities

- `health-check`: what the IDE checks of its own installation, and what it says about each part.
- `new-version`: finding out whether a newer release exists.
- `opening-from-windows`: opening program files that Windows hands to the IDE.

### Modified Capabilities

- `installer`: the choice of the folder, installing over an older version, `.bas` files, the licenses, and the version it
  shows.

## Impact

- **This repo.** New modules for the health check, the new version and the files handed over; `src\main.rs` reads its
  arguments; two more commands in the Help menu. `installer\` gets the pinned version, the notices and new checks in
  Windows Sandbox. New: `.github\workflows\release.yml` and `CHANGELOG.md`.
- **QB64Rust.** No change is asked of it here. The release 0.11.0 must hold the language server's colors, selection ranges
  and word origins (design D1). Its branch `fixing-things` has them since `cf7a748f`.
- **Dependencies.** No new crate in the IDE beyond `windows-sys`, which is already built for it. `cargo-about` is a tool
  of the release build only.
- **Documents.** `README.md`, `installer\README.md`, `docs\TODO.md`, `docs\DECISIONS.md` and study 01.
