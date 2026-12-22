# Proposal

## Why

Step 1 of `docs\studies\01-the-ide.md` §8, "the everyday window", roughly triples what the window does. Today the
window is a toolbar, the editor, a help pane, a list of problems and a status line, laid out by hand in
`src\app.rs`, and it has no tests (study §7). Every later feature of step 1 needs a place in the layout of §5
and a test of its own. So the frame and the tests come first: the menu bar, the three panels with one job each,
and a way to test the window without a person at it. The panel's test engineer asked for the tests first
(study §10).

## What Changes

- **Tests of the window**, on gpui-kit's headless test support (`#[gpui_kit::test]`, `gpui_kit::test`). The
  window can be built without starting `qb64rust` or opening a file dialog, so a test can drive it. Each
  feature of this change, and of the later changes of step 1, adds its cases.
- **A menu bar** with every command the window has: File (New, Open, Save, Save As, Exit), Edit (Undo, Redo,
  Cut, Copy, Paste, Select All, Find, Replace), View (the panels), Run (Run) and Help (Help on the word, About).
  Each item shows its key. Menus for commands that do not exist yet (Search, Debug, Tools) come with those
  commands.
- **The three panels of study §5.** Right: what is read beside the code, today Help. Bottom: lists, today
  Problems, and Output. Left: moving around the program; this change builds its place but nothing opens it
  yet, since the SUBs list comes in a later change of step 1. A panel is closed until something opens it, keeps
  its size while the IDE runs, and closes with its ✕ or with Esc.
- **Problems moves into the bottom panel**, as a tab. **Output** is a new tab there: the full text of the last
  build, so that the build's log can always be read (study §4, rule 5). The program's own console text moves
  there in a later change, together with its input.
- **Ctrl+F5 runs the program too.** Study §2: F5 runs with the debugger and Ctrl+F5 without. Until the debugger
  is built (step 3), both run without it.
- **The toolbar** keeps Run, New, Open, Save and Help, and the program's name.
- **How step 1 splits into changes** is written into study §8 (design D1).

## Capabilities

### New Capabilities

- `window-layout`: the menu bar, the toolbar, the three panels and what each holds, and how a panel opens and
  closes.

### Modified Capabilities

- `help`: the page is shown in the right panel, which also closes with Esc.
- `running`: the build's problems are a tab of the bottom panel; the Output tab holds the build's full text;
  Ctrl+F5 runs as F5 does.
- `program-files`: Save As, and Exit from the File menu.

## Impact

- `src\app.rs` is split: the layout and the panels into a module of their own, so that `app.rs` keeps the
  program's state and commands. Tests go in `tests\` or in `src\` modules under `#[cfg(test)]`.
- No new dependency: `gpui-kit` 1.0 already has the menu bar (`AppMenuBar`), tabs (`TabBar`), resizable panels
  and the test support (`test-support`, already a dev-dependency).
- Nothing changes in QB64Rust.
- `README.md`'s "What it does" and "Tests" sections, and study §7, are updated.
