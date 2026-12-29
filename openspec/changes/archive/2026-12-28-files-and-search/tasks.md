# Tasks

Standing rules: QB64Rust's `AGENTS.md`. The window tests answer for the server with `StandIn`, and use folders of their
own in the temporary folder.

It is handed over as two commits: groups 1 to 3, then groups 4 and 5. Each is whole by itself, with 6.1 run before each.

## 1. Files that are not BASIC

- [x] 1.1 Tell a file's kind from its name, and text from other files by a zero byte, in `src\files.rs` (design D7, D11);
  verify by unit tests of each ending in both cases, a name without an ending, an empty file and a picture's first bytes,
  and by a look at a real file in QuickBASIC 4.5's binary form
- [x] 1.2 Open plain text without the server, BASIC's colors and the typing aids, in UTF-8, and change the kind at Save As
  (specs `open-files`, `file-encoding`); verify by a window test of each scenario, and one that nothing is sent to the
  server for `qb64rust.toml`
- [x] 1.3 Refuse a file that is not text or is over 50 MB in every way of opening one (design D7, D12), and Run, Build
  Only and Check with plain text in front; verify by a window test of each, the size with a sparse file
- [x] 1.4 Keep the commands for BASIC off plain text, and Convert from adding a line to it (design D11; spec
  `open-files`); verify by a window test that goes through every command the requirement names, and one of Convert

## 2. The folder

- [x] 2.1 Work out the folder of the program in front, and pin one with Open Folder and Close Folder (design D1; specs
  `files-panel`, `window-layout`), with a question for a folder added to `Dialogs`; verify by unit tests of which folder
  is taken in each scenario, by a window test in which the server names the program after the panel is open, and by one of
  the menu items
- [x] 2.2 Keep an opened folder in the session (spec `session`); verify by a window test of both scenarios, and by a unit
  test that a session without a folder is read

## 3. The Files panel

- [x] 3.1 Read one folder level in the background, sorted and without hidden names (design D4); verify by unit tests, a
  folder that cannot be read among them
- [x] 3.2 Draw the tree as a tab of the left panel, with its key, its menu item and opening a file (specs `files-panel`,
  `window-layout`); verify by a window test of each scenario
- [x] 3.3 Mark the file in front, and read the open folders again when the window comes to the front, after a save and
  after a build; verify by a window test of each scenario
- [x] 3.4 The right-click menus (Find in This Folder comes with 4.2); verify by a window test that the right path is handed
  to Show in Explorer

## 4. Find in Files

- [x] 4.1 Write `src\search.rs` with the crate `ignore` (design D5, D6, D7); verify by unit tests of case, whole words,
  several matches in a line, an emoji before a match, code page 437, unsaved text, `.gitignore` with and without Git, a
  `.gitignore` above the panel's folder, one between it and the searched subfolder, a file over 4 MB, the limit of 2,000
  lines and the stop flag
- [x] 4.2 The search box, the two choices, the progress, Stop and the results in the Find Results tab, shared with Find
  All Uses (design D8, D9; spec `find-in-files`); verify by a window test of each scenario, and that the tests of Find
  All Uses still pass
- [x] 4.3 Time a search in Civil War Strategy's folder with a release build; verify that it takes less than a second, or
  write down how long it took and why. 0.1 to 0.15 s for 266 text files (2026-12-28). One first search took 2.9 s: its
  files were not in the disk's cache, and a compile was running

## 5. Replace

- [x] 5.1 Move the opening of closed files out of `rename` into a function for both; verify that the tests of Rename pass
  unchanged
- [x] 5.2 Replace the listed matches, all or none (design D10); verify by a window test of each scenario, and of two
  matches in one line, a file deleted meanwhile, and a closed file in code page 437 that keeps its other bytes at the save

## 6. Checks of the whole

- [x] 6.1 Run `cargo fmt --check`, `cargo clippy --all-targets` and `cargo test`; verify all three end clean
- [x] 6.2 Drive the IDE on the hidden desktop with the released `qb64rust` and a copy of Civil War Strategy: the panel, a
  file opened from it, `qb64rust.toml`, a search, a replacement in three files and its Undo; verify each by a
  screenshot in the light and the dark theme
- [x] 6.3 Update `README.md`, study 01 §5, §6 and §8 (the four changes of step 4) and `docs\DECISIONS.md`; verify the line
  count against `wc -l` of `src\*.rs`

## Workflow follow-up

- Archive `debugger` before this change.
- Archive this change once the user has looked at the window.
