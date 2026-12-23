# Tasks

Standing rules: QB64Rust's `AGENTS.md`. Each group runs `cargo test` and `cargo clippy --all-targets` on what it
touched, and updates `README.md`'s "What it does" for what it adds. The run of 8.2 is the change's one look at the
real window.

## 1. First: what the rest rests on

- [x] 1.1 Make the first window fit the screen (design D14; spec `window-layout`, "The window fits its screen");
  verify by unit tests of the size for free areas of 1214 by 603 and 1920 by 1040 pixels, and by one start of the
  real IDE on this machine whose frame is measured against the allowance
- [x] 1.2 Check with the built `qb64rust lsp` what `qb64rust/program` answers for an include file in the server's own
  folder, in another folder, and with its program not open; verify by writing the three answers into design D2, and
  change D2 or the server's start folder if another folder gives `none`

## 2. The declared encoding, in QB64Rust

- [x] 2.1 Add the request `qb64rust/declaredEncoding` to `crates\lsp` (design D8), with its requirement in QB64Rust's
  spec `editor/language-server`; verify by server tests for each value of `by`, for a file not open, and for null
- [x] 2.2 Update QB64Rust's `docs\studies\73-ide.md` §3 with the request; verify that `just quick` passes there, and
  hand the files over as a change of QB64Rust's own

## 3. Reading and writing files

- [x] 3.1 Write `src\files.rs`: the code page 437 table, the choice of encoding, line endings, the byte order mark,
  and the character that does not fit (design D8 to D11; spec `file-encoding`); verify by unit tests of each
  scenario that needs no window, all 256 bytes there and back, and the table against `qb64rust convert`'s recorded
  output
- [x] 3.2 Use it for Open, Save, Save As and Run, and send `qb64rust/documentEncoding` before a document is opened;
  verify by window tests that a code page 437 file shows `╔═╗` and is saved with its bytes, and that `日` in it stops
  the save with its line in the status line

## 4. Tabs

- [x] 4.1 Move the editor, document, path and `named` of `Ide` into a `Tab`, with one tab and no change of behavior
  (design D1); verify that today's window tests pass with changes only to the helpers they share
- [x] 4.2 Open several files: the row of tabs, the unsaved mark, New and Open in a tab of their own, a file open once,
  the tab keys, closing a tab with its question, Save All (specs `open-files` and `program-files`; design D14a); verify
  by a window test for each scenario that does not need the session
- [x] 4.3 Send each diagnostic to its tab, and make the status line follow the tab in front (spec `editing`); verify
  by window tests that feed diagnostics for two addresses
- [x] 4.4 Build the program of the file in front and save its changed files (design D2; spec `running`); verify by
  window tests that feed `qb64rust/program` and check what would be built, what was saved, and the message for
  `lib.bm`

## 5. Moving around

- [x] 5.1 Write `src\places.rs` and the Search menu with Find, Replace, Go to Line, Go Back and Go Forward (design
  D12; specs `open-files` and `window-layout`); verify by unit tests of the list of places, and window tests of Go to
  Line for a line, one past the end, `abc` and Esc
- [x] 5.2 Open the other file for a definition, through the editor's `show_document`, and for a click on a problem
  (specs `editing` and `running`); verify by window tests with a definition in `armies.bm`, a problem in `turn.bm`,
  and a problem in a file that does not exist

## 6. The session

- [x] 6.1 Write `src\session.rs`: the folder, the lock, `session.json`, the unsaved texts and `recent.json` (design
  D3 to D5); verify by unit tests of writing and reading back, a damaged `session.json`, a damaged entry, two holders
  of the folder, and text left by a second one
- [x] 6.2 Keep unsaved text while typing and at a close, and bring the session back at the start (spec `session`);
  verify by window tests that close and open the window on the same data folder, for a named file, an "Untitled" one,
  a deleted one and one changed on disk, and one where the folder cannot be written
- [x] 6.3 Reopen a closed tab, and list recent programs in the File menu (specs `open-files` and `program-files`);
  verify by window tests, one of them across a restart
- [x] 6.4 Keep the panels' sizes and the window's place (spec `window-layout`, "A panel keeps its size"; design D14);
  verify by a window test of the Help panel's width across a restart, and unit tests of a place on a missing screen
- [x] 6.5 Name the data folder, and that an uninstall leaves it, in `README.md` and `installer\README.md`; verify
  against the folder a run of the IDE made

## 7. Changes on disk, the history and conversion

- [x] 7.1 Write `src\history.rs`: adding a version, listing, what is kept, and the four settings of `settings.json`
  (design D7 and D7a; spec `local-history`), and name the file and its keys in `README.md`; verify by unit tests, with
  given times and sizes, of each scenario of the days, the limits, off and a wrong setting, an unchanged save and a
  folder that cannot be written
- [x] 7.2 Notice a change on disk when the window becomes active and before a write, with the bar and its three
  choices (design D6; spec `open-files`); verify by window tests of each scenario, and that the text not chosen is in
  the history
- [x] 7.3 Show the history in the right panel, with the comparison and Restore (design D13); verify by window tests
  that a deleted line is shown, that Restore writes no file and that Undo takes it back
- [x] 7.4 Add the Encoding menu and the encoding in the status line: reading again, converting, and the `'$ENCODING`
  line (spec `file-encoding`); verify by window tests of each scenario, Undo of a conversion among them
- [x] 7.5 Make a new program UTF-8, with the line added at its first character above 127 (design D8a; spec
  `file-encoding`); verify by window tests of each scenario, a restart between two `é` among them

## 8. Checks of the whole

- [x] 8.1 Run `cargo fmt --check`, `cargo clippy --all-targets` and `cargo test`; verify all three end clean
- [x] 8.2 Run the IDE on Windows with a built `qb64rust` that has 2.1, through gpui-kit's driver, and go through the
  scenarios a headless test cannot reach: Run from an include file, a definition in another file, the error after an
  accent, the program that prints `é`, the IDE ended by its process id with text unsaved, two IDEs at once, and the
  start with 20 files, timed; verify each by a screenshot or its result, and record what was not reached
- [x] 8.3 Update study 01 §7 (what it is today, with the line count) and §8 (`files-and-session` done), and the
  README's "What is not done" and "Tests"; verify the line count against `wc -l` of `src\*.rs`

## Workflow follow-up

- The small screen is seen in Windows Sandbox at the next run of `installer\sandbox\run.py` (step 2's installer), not
  in a run of its own.
- Archive the change once 8.2 is done and the user has looked at the window.
