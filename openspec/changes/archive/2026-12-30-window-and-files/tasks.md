# Tasks

Standing rules: QB64Rust's `AGENTS.md`. The window tests answer for the server with `StandIn`, use folders of their own in the
temporary folder, and never reach the real Recycle Bin.

The change is handed over once, as one commit here and one in QB64Rust. The groups are the order of the work.

## 1. The language server (in QB64Rust)

- [x] 1.1 Check that the main checkout's branch has no open work of another session in `crates\lsp`; verify with
  `git status` there, and ask the user before going on if it has
- [x] 1.2 Find the `$INCLUDE` lines of a file that name a given path, and write the new name in the line's style (design D20,
  D21); verify by unit tests of both slashes, a name that starts with a slash, another letter case, two includes in one
  comment, a line in a `$IF` branch that is off, a file in code page 437, and a name found in the compiler's folder
- [x] 1.3 Answer `workspace/willRenameFiles` for files and folders, with `searchIn`, the limit and the messages (design D19,
  D22, D25); verify by tests over the protocol: a file named by two programs of which none is open, unsaved text of an open
  document, a moved file's own lines, a folder moved whole, a module, the main file of `qb64rust.toml`, and the limit
- [x] 1.4 Add the requirement to `openspec\specs\editor\language-server\spec.md`, a row to `docs\DECISIONS.md` and a line to
  `CHANGELOG.md` there; verify with `openspec validate` and `just quick`
- [x] 1.5 Time the request in Civil War Strategy's folder; verify that it takes less than a second, or write down how long it
  took and why. It took 0.3 to 0.7 s on 2026-12-29, and up to 1.2 s while another build ran, for 2,146 folders. Most of
  them are copies in `tests\out`, which Git ignores and the request reads

## 2. The window

- [x] 2.1 Draw the column of icons and give the left panel its three views, with the badge on Files (design D1, D4; specs
  `window-layout`, `breakpoints`, `debug-session`); verify by a window test of each scenario
- [x] 2.2 Move Find in Files and Find All Uses to the Search view (design D2; specs `find-in-files`, `editing`); verify that
  their tests pass with only the place changed
- [x] 2.3 Put the SUBs list below the tree as the Outline (design D3; spec `sub-list`); verify by a window test of each
  scenario
- [x] 2.4 Always draw the row of tabs, and hide and show the toolbar with its buttons moving to that row (design D5, D6; specs
  `window-layout`, `open-files`, `settings`); verify by a window test of each scenario, and a unit test that settings without
  the key show the toolbar
- [x] 2.5 Draw the path above the code (design D7); verify by a window test of each scenario, one in which the cursor moves with
  no question to the server, and one of a file outside the folder
- [x] 2.6 Keep the errors by path, and draw the status line's parts except the branch (design D11); verify by a window test of
  each scenario, one of an error in a closed include file, and one against the real server that its errors go when the last
  file of the program is closed

## 3. Looking at files

- [x] 3.1 Reuse one tab for clicks in the tree, and leave the keys there (design D8, D9; specs `open-files`, `files-panel`,
  `session`); verify by a window test of each scenario
- [x] 3.2 Find a file by its name in the box (design D10); verify by unit tests of the order and of several words, and by a
  window test of each scenario
- [x] 3.3 Mark errors and ▷ in the tree, and add Collapse All (design D11, D13); verify by a window test of each scenario
- [x] 3.4 Read Git's state in the background, for the marks and the branch (design D12); verify by unit tests of its output
  (M, A, U, a conflict, a renamed file, ignored names, a name with a space, one outside ASCII, a detached head, a repository
  above the folder), and by window tests with a repository made in the temporary folder, one without Git among them

## 4. Changing files

- [x] 4.1 Write `src\file_changes.rs`: names, making, renaming, moving, copying (design D15; spec `file-changes`); verify by unit
  tests of each refusal, a change of letter case only, "copy" and its numbers, and a folder into itself
- [x] 4.2 Move what belongs to a path when the path changes (design D15); verify by a window test of each scenario of "Open tabs
  follow their files", and that the server is told of the closed and the opened document
- [x] 4.3 Draw the box for a name in the tree, with F2, the buttons and the menu of a row (design D14); verify by a window test
  of each scenario, and one in which the tree is read again while the box is open
- [x] 4.4 Cut, copy, paste and drag (design D17, D18); verify by a window test of each scenario
- [x] 4.5 Delete to the Recycle Bin behind `Dialogs` (design D16); verify by window tests with a stand-in, and by hand with one
  file in a scratch folder, looked for in the Recycle Bin and put back

## 5. The lines that include a file

- [x] 5.1 Ask the server before a rename or a move, and ask the user after it (design D23); verify by a window test of each
  scenario, one of a server without the request, and one that does not answer
- [x] 5.2 Change the lines and save them, all or none (design D24); verify by a window test of each scenario, one of a closed
  file in code page 437 that keeps its other bytes, and one of Undo in an open file
- [x] 5.3 Always Change Them, with its setting (specs `file-changes`, `settings`); verify by a window test of both scenarios

## 6. Checks of the whole

- [x] 6.1 Run `cargo fmt --check`, `cargo clippy --all-targets` and `cargo test`; verify that all three end clean
- [x] 6.2 Drive the IDE on the hidden desktop with the new `qb64rust` and a copy of Civil War Strategy: the window, the toolbar
  hidden, a stop at a breakpoint, looking through files, Ctrl+P, the marks, and `rules\army.bm` renamed with its lines
  changed, after which the game and its tests build; verify each by a screenshot in the light and the dark theme beside the
  drawing
- [x] 6.3 Update `README.md` (with the design's risk about Git in a downloaded folder), study 01 §4, §5, §6 and §8, study 03 (what is built), and `docs\DECISIONS.md`; verify the line
  count against `wc -l` of `src\*.rs`

## Workflow follow-up

- Archive this change once the user has looked at the window.
- The IDE's next release needs a QB64Rust release that holds group 1; until then the offer appears only with a local build.
