# Tasks

Standing rules: QB64Rust's `AGENTS.md`. Each group runs `cargo test` and `cargo clippy --all-targets` on what it
touched. The run of 6.2 is the change's one look at the real window.

## 1. Tests first, with no change of behavior

- [x] 1.1 Add `Setup` and the `Dialogs` trait (design D2, D3): `Ide::new` builds the real ones, and a test builds
  the window with no compiler, a temporary folder for the untitled file and a dialog that answers at once;
  verify `cargo run --release` behaves as before (window opens, F5 runs `PRINT "Hello, world!"`) and
  `cargo test` passes
  - `src\setup.rs`. `cargo build` has no warning and `cargo test` passes. The look at the real window is left
    to 6.2, the change's one run of it, which goes through the same scenarios.
- [x] 1.2 Write the first window tests on `gpui_kit::test` (`TESTING.md` of `gpui-kit` 1.0.0) for what the window
  does today: the toolbar's buttons and "Untitled" at the start; Save on an untitled program asks once, then
  writes without asking (spec `program-files`); Open shows the file's text and its name in the title; the
  status line names `QB64RUST` when no compiler is found (spec `editing`); verify `cargo test` runs them
  headless, with no window on the screen
- [x] 1.3 Move the drawing out of `src\app.rs` into `src\layout.rs`, and the key bindings into `src\menus.rs`
  (design D6), changing no behavior; verify the tests of 1.2 still pass and `app.rs` holds no `render_*`
  function

## 2. The menu bar

- [x] 2.1 Try `AppMenuBar` and `TabBar` in a headless test before building on them: give gpui one menu with one
  action, open it by a click, choose the item, and check the action ran; do the same for a tab; verify the
  result, and if either does not work headless, record which in design D4's risk and test the state behind it
  instead
  - Both work headless (`src\library_tests.rs`, kept to guard an update of the library). The menus are read
    from `GlobalState::set_app_menus`, not `cx.set_menus`; design D4 corrected. A tab bar's tabs are found
    inside its element `tabs-inner`, which every tab bar has under its own id.
- [x] 2.2 Build the menus File, Edit, View, Run and Help (design D4; spec `window-layout`, "The menu bar holds
  every command"), with F5 and Ctrl+F5 both on Run (design D8); verify by tests that Run, Save and Help on the
  word run from the menu, and that the File menu shows the keys of New, Open and Save
  - `src\menus.rs`. Each menu gets its items in the task that builds their command: Edit in 2.3, Save As and
    Exit in 2.4, View in 3 and 4. Help also holds About, which shows the version and the compiler in the help
    pane. Help on the word from the menu is tested in 3.3, where F1 with no server learns to say why.
- [x] 2.3 Connect the Edit menu to the editor's own actions (`input::{Undo, Redo, Cut, Copy, Paste, SelectAll,
  Search, Replace}`); verify by a test that Undo from the menu removes a typed `X`, and that Find opens the
  editor's find bar
- [x] 2.4 Add Save As and Exit (spec `program-files`); verify by tests that Save As writes the new file, leaves the
  old one as it was and changes the title; check in a test whether `LspClient` ends `qb64rust lsp` when it is
  dropped (design D10), and make it do so if it does not
  - `LspClient` already ends the server when dropped: its `Drop` sends `exit` and kills the child
    (`src\lsp_client.rs`). Read, not tested: a test of it needs a built `qb64rust`. Exit closes the window,
    then quits; gpui's test platform does nothing on quit, so the test checks that the window closed.

## 3. The panels

- [x] 3.1 Lay out the left, middle and right `resizable` groups and the bottom panel (design D5), each closed at
  the start, each with a ✕, its size kept while the IDE runs (spec `window-layout`, "Three panels", "A panel
  keeps its size"); verify by tests that the first start shows no panel, and that a panel closed and opened
  again has the size it was given
- [x] 3.2 Bind Esc in the panels' key contexts (design D7); verify by tests that Esc in a panel closes it and
  puts the focus back in the editor at its cursor, that the other panel stays open, and that Esc in the code
  closes nothing
- [x] 3.3 Move Help into the right panel (spec `help`); verify by tests that F1 opens it, that its ✕ closes it,
  and that a page with no word says so; check that F1 with no compiler says what is missing
  - F1 with no server now opens Help and says why, instead of doing nothing. A word with no page needs the
    server, so it is checked in 6.2 with Help on `PRINT`.

## 4. Problems and Output

- [x] 4.1 Move the list of problems into a Problems tab of the bottom panel, opened by a failed build (spec
  `running`, "A failed build lists its problems"; spec `window-layout`, "A panel opens when it is used");
  verify by tests that feed `finish_build` a failed build that the panel opens on Problems, a click on a problem
  moves the cursor to its line, a problem in `bad.h` names that file, and a clean build opens no panel
- [x] 4.2 Keep the compiler's whole output in `Built` (design D9) and show it in an Output tab (spec `running`,
  "The build's full text can be read"); verify by a unit test of `compiler::build`'s result type and by window
  tests that Output shows the text after a build, says no build has run before one, and does not open by itself

## 5. Documents

- [x] 5.1 Write design D1's table of step 1's changes into `docs\studies\01-the-ide.md` §8, under the step's row,
  and update §7 (what it is today: the menu bar, the panels, the tests, the line count); verify §7's line count
  matches `wc -l` of `src\*.rs`
- [x] 5.2 Update `README.md`'s "What it does" (menu bar, panels, Output, Save As, Ctrl+F5) and "Tests" (the window
  tests, how to run them, what is still checked by hand); verify each command in it runs as written

## 6. Checks of the whole

- [x] 6.1 Run `cargo fmt --check`, `cargo clippy --all-targets` and `cargo test`; verify all three end clean
- [x] 6.2 Run the release build on Windows with QB64Rust's release `qb64rust` and go through each scenario of the
  specs of this change by hand or through gpui-kit's driver, the file dialogs through Windows UI Automation as
  before; verify each by a screenshot or its visible result, and record what was not reached
  - Run on 2026-12-21 through the driver, which needs the debug build (`--features driver`), with QB64Rust's
    release `qb64rust`. Seen in screenshots: no panel at the start; the File menu with Ctrl+N, Ctrl+O and
    Ctrl+S; F1 on `PRINT` shows its page in the right panel, and its ✕ closes it; F1 on a variable; Esc in
    Help closes Help and leaves the bottom panel open; Ctrl+F5 builds and runs ("untitled1.exe ended"); a
    failed F5 opens Problems, a click on a problem puts the cursor on its line, and Output shows the
    compiler's whole text.
  - Two faults found and fixed, each with a test where headless can see it: the bottom panel opened 100 px
    high the first time (now 200 px, `a_panel_opens_the_first_time_at_its_own_size`), and the problem rows
    were centered (now at the left, seen in a screenshot only).
  - Not reached: the real file dialogs (Save, Save As, Open), and the release build itself. The window tests
    cover the dialogs' callers with a stand-in.

## Workflow follow-up

- Archive the change once 6.2 is done and the user has looked at the window.
