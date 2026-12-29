# Proposal

## Why

The IDE opens one file at a time through a dialog, and Ctrl+F searches one file. A program of many files, such as Civil
War Strategy with 63 BASIC files, needs its files in view and one search over all of them. This is the first of four
changes of step 4, Projects (`docs\studies\01-the-ide.md` §8).

## What Changes

- **The Files panel**, a tab on the left: the folder of the program in front, as a tree. A click opens a file. No
  project has to be made, and opening a single file stays as it is.
- **Open Folder** in the File menu, for showing a folder that is not the program's own. Close Folder goes back.
- **Find in Files**, on Ctrl+Shift+F: a search for text in the folder and in the open files, with their unsaved
  changes. The Find Results tab shows the lines. Match Case and Whole Word are the two choices.
- **Replace in the files found.** The files are changed in their tabs and not saved, so Undo takes it back, as with
  Rename.
- **Files that are not BASIC open as plain text.** Today the IDE treats every file as BASIC, so the server checks
  `qb64rust.toml` or a `README.md` as a program.

Not in this change:

- Making, renaming, moving and deleting files in the panel. Show in Explorer opens the place where that is done.
- A search of only the program's files, which study 01's drawing 6 has as a box to tick. The language server does not
  say which files a program holds, so that needs a request in QB64Rust first.
- Search patterns (regular expressions).
- The other changes of step 4: New project, the settings form, choosing the program and cleaning the build files; the
  command list and the key sets; the split editor and running in the browser.

## Capabilities

### New Capabilities

- `files-panel`: the tree of a folder's files on the left, which folder it shows, and opening a file from it.
- `find-in-files`: searching text over the folder and the open files, its results, and replacing in them.

### Modified Capabilities

- `open-files`: a file that is not BASIC opens as plain text, which the commands for BASIC leave alone. A file that is
  not text, or is over 50 MB, does not open.
- `file-encoding`: a plain text file with no byte above 127 is UTF-8.
- `running`: Run also saves the changed plain text files in the program's folder.
- `session`: a folder opened with Open Folder comes back at the next start.
- `window-layout`: Files opens on the left; the Search menu gains Find in Files, and the File and View menus their
  commands.

## Impact

- **This repo.** New modules `src\search.rs` (the search itself, without the window), `src\find_files.rs` (its commands)
  and `src\files_panel.rs`. Changes in `src\files.rs`, `src\tabs.rs`, `src\tools.rs`, `src\layout.rs`, `src\menus.rs`,
  `src\session.rs`, `src\setup.rs`, `src\saving.rs` and `src\app.rs`.
- **QB64Rust.** Nothing changes there.
- **Dependencies.** `ignore` 0.4 (MIT or Unlicense), which reads `.gitignore`. gpui-kit's build already compiles it for
  a macro, but it is new in the program itself. `regex` 1 (MIT or Apache-2.0), which finds a text in any letter case; it
  was in the program already, through other crates.
- **Order.** The change `debugger` is archived first: both change the requirement on the three panels.
- **Documents.** `README.md`, study 01 §5, §6 and §8, and `docs\DECISIONS.md`.
