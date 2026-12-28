# Tasks

Standing rules: QB64Rust's `AGENTS.md`. Builds of the installer and runs of Windows Sandbox are heavy work: check first
that no other session's is running. They come once, in group 7, except where a task says otherwise.

## 1. QB64Rust 0.11.0

- [x] 1.1 Check QB64Rust's tag `v0.11.0` (design D1): its release has `qb64rust-win-x64-0.11.0.zip`, and the `qb64rust.exe`
  in it answers `initialize` with semantic tokens, selection ranges, typing help and rename, and names a word's origin in a
  hover. Verify by the server's own answers, recorded here. Stop the change if one is missing
  - Asked on 2026-12-27, `qb64rust.exe` 0.11.0 of that zip answered `initialize` with every capability in `NEEDED` of
    `src\health.rs`. It answered semantic tokens, selection ranges, typing help, rename, references, the parameter hint,
    format and symbols for a small program, and its hover on `PRINT` ends with "From QuickBASIC 4.5."
- [x] 1.2 Write `installer\qb64rust.json`, and let `build.py` read the version, the tag and the SHA-256 from it (design D2);
  verify by `installer\test_build.py`: a zip with another hash is refused
- [x] 1.3 Run the IDE's window by hand against that `qb64rust.exe` through gpui-kit's driver: colors, Expand Selection, a
  hover's origin; verify by screenshots

## 2. The folder and the install over an older version

- [x] 2.1 Measure which characters in the toolchain's path fail with 0.11.0 (design D3): one build of `hello.bas` for each,
  with the toolchain behind a folder link of that name where that gives the same failure as `&`, else a copy; verify by a
  table in `installer\README.md`
- [x] 2.2 Show the page for the folder, refuse such a path there and in a silent install, and offer another folder when the
  profile's fails; verify by a test that the script's characters and the IDE's are the same, and by run `folder` in 7.3
- [x] 2.3 Close a running IDE and its language server before the files are replaced (design D4); verify by run `upgrade`
  in 7.3
- [x] 2.4 Take the installer's version and file name from `Cargo.toml` (design D11); verify by `installer\test_build.py`

## 3. `.bas` files

- [x] 3.1 Open the files named on the command line, beside the session (design D6); verify by a window test of each scenario
  of "A file named at the start is opened"
- [x] 3.2 Hand the files to a running IDE through `<data>\open\`; verify by unit tests with two claimants of one request,
  one that nobody claims and three at once, and by a window test that a request opens a tab
- [x] 3.3 Register the type and the box in the installer, and undo both in the uninstall (design D5); verify by run `files`
  in 7.3

## 4. The health check

- [x] 4.1 Write `src\health.rs` with the five parts and their advice (design D7); verify by unit tests with stand-ins for the
  compiler: each part failed, an older version, a build past its limit
- [x] 4.2 Show it as a page from Help, Check the Installation, the build's row last; verify by a window test, and measure
  what the look into `<data>\open\` costs an idle IDE
- [x] 4.3 Add `--check <file>`; verify by a test of the exit code and the report, and by a run with 0.11.0's compiler
- [x] 4.4 Show the version of QB64Rust in About; verify by a window test

## 5. The new version

- [x] 5.1 Read the version from the redirect and compare it (design D8); verify by unit tests: newer, the same, 0.10.0 against
  0.9.0, no release, no network, an answer that is no version
- [x] 5.2 Add Help, Check for a New Version, with a page and its link; verify by a window test with a stand-in for the
  request, and by one real request, which finds no release yet

## 6. The licenses and the release's workflow

- [x] 6.1 Make `THIRD-PARTY-NOTICES.txt` with `cargo about`, with the source of the MPL-2.0 crates and the Lucide icons
  (design D9), and stage it with `LICENSE`; verify by a test that every crate of `cargo tree -e normal` for Windows is named
- [x] 6.2 Write `CHANGELOG.md` with the first version, and bring the words "prototype" and "not released yet" in `README.md`
  and `Cargo.toml` up to date; verify by reading both
- [x] 6.3 Say in `README.md` how to install, what SmartScreen shows and how to compare the SHA-256; verify against what 7.4
  finds
- [x] 6.4 Write `.github\workflows\release.yml` (design D10); verify by a test of the check of the versions, and by a run
  started by hand in 7.2

## 7. The candidate

- [x] 7.1 Run `cargo fmt --check`, `cargo clippy --all-targets`, `cargo test` and the Python tests; verify all end clean
- [x] 7.2 Ask the user to push the branch, then start the workflow by hand and fetch its installer; verify that it published
  nothing and that no private path is in any file
- [x] 7.3 Write the runs `install`, `upgrade`, `folder` and `files` of design D12 and run them on that installer; verify by
  each run's `results.json` and pictures: the health check all working, F5 and the tutorial in the installed IDE
- [x] 7.4 Download the candidate in a browser in Windows Sandbox with its network on, and record what SmartScreen shows; where
  the sandbox shows nothing, ask the user to look once on a real Windows
  - Seen on 2026-12-27 (`installer\README.md`, "Measured"). The file was marked as a download by hand, since a
    candidate has no public address that a browser in the sandbox could take it from
- [x] 7.5 Bring `installer\README.md` up to date: the sizes and times with 0.11.0, and what no longer holds of 0.9.0. Remove
  the installer's item from `docs\TODO.md`, and update study 01 §6, §7, §8 and §12
- [x] 7.6 Ask the user for the version and for the tag, with the candidate's results, and add the row to `docs\DECISIONS.md`;
  verify after the tag that the release has its two files and notes, and that Check for a New Version in the installed IDE
  says that it is the newest
  - Released on 2026-12-27 from `6796796`: the installer (92,105,050 bytes) matches its `.sha256`, and the notes are the
    changelog's section. The version check was run by its test `github_answers`, not by the menu of the installed IDE:
    "You have version 0.1.0. This is the newest version."

## Workflow follow-up

- Archive the change once the release is out.
