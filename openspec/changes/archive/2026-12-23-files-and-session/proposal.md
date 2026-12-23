# Proposal

## Why

The IDE holds one program at a time, and work is easy to lose in it. Opening or starting another program replaces
the text in the editor, saved or not, and closing the window drops unsaved changes without a word. A code page 437
file is damaged by a save: its bytes above 127 become replacement characters. These come before the other features
of step 1, because nobody can do a day's work in an editor that loses text (`docs\studies\01-the-ide.md` §8,
change 3 of step 1).

## What Changes

- **Tabs.** Each open file has a tab with its own text, cursor and undo. The tabs are drawn when a second file is
  open. Open, New, Go to definition and a click on a problem use them. Save All is new.
- **Run builds the program, whichever of its files is in front.** With `turn.bm` in front, F5 builds the program
  that includes it, which the language server names.
- **Work is never lost.** Closing the IDE never asks to save. Unsaved changes are kept as they are typed and come
  back at the next start, after a crash too. Closing a tab with unsaved changes asks: Save, Don't Save or Cancel.
- **The session comes back**: the tabs, their cursors, the panels' sizes and the window's place.
- **Recent programs**, in the File menu.
- **A change on disk by another program is noticed**, and Save does not overwrite it unasked.
- **A local history**: each saved version of each file, to compare with the text in the editor and to restore,
  without Git. Four settings say how much is kept.
- **Code page 437 and UTF-8.** A file opens in its own encoding, is saved in it, and can be converted. A new program
  is UTF-8. The status line names the encoding. Line endings and a byte order mark are kept too.
- **Moving around**: go to line, go back and go forward, in a new Search menu, which Find and Replace move to.
- **The first window fits the screen.** On a screen of 1214 by 651 pixels the status line was below the bottom edge
  (`installer\README.md`).

Not in this change: a form for the history's settings, which are in a file until change 7 of step 1
(`look-and-settings`); a new program in the edition `next`, which needs a line `$EDITION:NEXT` in QB64Rust first (its
`TODO.md`); the Files panel and find in files (step 4), opening a file named on the command line (step 2,
with `.bas` files opening in the IDE), and Git (step 7).

## Capabilities

### New Capabilities

- `open-files`: several files open at once in tabs, closing and reopening a tab, moving between places, and a file
  changed on disk by another program.
- `session`: what comes back at the next start, unsaved work above all, and where the IDE keeps it.
- `local-history`: the saved versions of each file, comparing and restoring them, and how long they are kept.
- `file-encoding`: the encoding, line endings and byte order mark of a file, and converting between encodings.

### Modified Capabilities

- `program-files`: a new program and an opened one get a tab instead of replacing the text; the start brings back
  the session; Save All and recent programs are added; Exit keeps unsaved work.
- `running`: Run builds the program of the file in front and saves its changed files; a click on a problem in
  another file opens that file.
- `editing`: the status line is about the file in front; a definition in another file opens it.
- `window-layout`: the Search menu; History beside Help in the right panel; the panels' sizes are kept from one
  start to the next; the window fits its screen.

## Impact

- **This repo.** `src\app.rs` holds one editor, path and server document today, and gets a list of them. New modules
  for reading and writing files, the session and the history. `Setup` gets the folder the IDE keeps its data in, so
  that tests use one of their own.
- **QB64Rust.** One small addition to `qb64rust lsp`: a request that names a file's declared encoding (design D8).
  The IDE works without it, with an older compiler.
- **Dependencies.** `similar`, `sha2` and `flate2`, all in `Cargo.lock` already.
- **On the user's disk.** A folder `%LOCALAPPDATA%\qb64rust-ide` with the session, unsaved text, the history and its
  settings. An uninstall leaves it.
- **Documents.** `README.md`, `installer\README.md` and studies 01 §7 and §8.
