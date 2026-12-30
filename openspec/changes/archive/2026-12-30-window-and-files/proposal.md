# Proposal

## Why

The Files panel only shows files and opens them. A program of many files also needs them made, renamed, moved and
deleted without leaving the window, and needs to show where the errors and changes are. The user ranked the file browser
above every other open feature on 2026-12-29, and chose VS Code's layout for it from drawings
(`docs\studies\03-other-ides-ui.md` §5, `docs\studies\01-mockups\window-like-vscode.html`).

## What Changes

**The window**

- **A column of icons at the left**: Files, Search, and Run and Debug, with Help and Settings at its foot. They take the
  place of the left panel's tabs. An icon for Changes and one for Tests come with those features.
- **The SUBs list becomes OUTLINE**, a part of the Files view below the tree. Ctrl+Shift+O still opens it.
- **The Search view** holds Find in Files, its results and Find All Uses, which are at the bottom today.
- **The Run and Debug view** holds the call stack and the breakpoints. Variables and Watch stay tabs at the right.
- **The toolbar can be hidden.** Run then stands at the right of the tabs.
- **A path above the code** names the file's folders, the file, and the SUB that the cursor is in.
- **The status line** also shows the Git branch, how many errors and warnings there are, and the cursor's line and column.

**The files**

- **A box finds a file by its name**, above the tree and on Ctrl+P.
- **Marks in the tree**: a file's errors, M and U from Git, and ▷ for the program that Run starts.
- **One tab is reused** by clicks in the tree, until the file is edited or double-clicked. **BREAKING** for a habit: such a
  click leaves the keys in the tree, as in VS Code.
- **New File, New Folder, Rename, Cut, Copy, Paste and Delete** in the tree, and moving by dragging. Delete goes to the
  Recycle Bin.
- **After a rename or a move the IDE offers to change the `$INCLUDE` lines** that name the file. The language server finds
  them.

Not in this change:

- The Changes view with commit, the Timeline below the tree, the Tests view, conditions on breakpoints, and Sticky Scroll.
  The user chose their form too. History stays a tab at the right until the Timeline is built.
- Undo of a rename, a move or a deletion of a file.

## Capabilities

### New Capabilities

- `file-changes`: making, renaming, moving, copying and deleting files in the tree, and what happens to open tabs and to
  the `$INCLUDE` lines.

### Modified Capabilities

- `window-layout`: the icons, the views of the left panel, the toolbar that can be hidden, the path above the code, and
  the status line.
- `files-panel`: the box that finds a file, the marks, the menu of a row, and what a click does.
- `sub-list`: the list is the Outline part of the Files view.
- `open-files`: the row of tabs is always shown, and one tab is reused.
- `find-in-files`: the search and its results are in the Search view.
- `editing`: Find All Uses lists in the Search view.
- `breakpoints`: the list is in the Run and Debug view.
- `debug-session`: the call stack is in the Run and Debug view.
- `session`: the reused tab comes back as such.
- `settings`: the form also holds the toolbar and what happens to the `$INCLUDE` lines.

## Impact

- **This repo.** `src\layout.rs`, `src\files_panel.rs`, `src\app.rs`, `src\tabs.rs`, `src\menus.rs`, `src\tools.rs`,
  `src\find_files.rs`, `src\debug_panels.rs`, `src\debugging.rs`, `src\session.rs`, `src\settings.rs` and `src\setup.rs`
  change. New modules hold the changes to files, the reading of Git's state, and the search for a file by name.
- **QB64Rust.** `qb64rust lsp` answers `workspace/willRenameFiles`. VS Code with QB64Rust's extension gains the same. This
  is a commit of its own in that repository. An IDE with an older toolchain works without the offer.
- **Dependencies.** No new crate. Git is a program that the IDE runs when it is there.
- **Documents.** `README.md`, studies 01 and 03, and `docs\DECISIONS.md`.
