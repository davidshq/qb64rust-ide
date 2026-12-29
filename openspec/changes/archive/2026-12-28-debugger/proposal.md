# Proposal

## Why

When a program does the wrong thing, the IDE can only run it again. QB64Rust has a debugger, `qb64rust dap`, which
speaks BASIC, and the installer already carries all it needs. The window has no way to use it. The debugger is step 3 of
study 01 (`docs\studies\01-the-ide.md` §8), and the step after the 0.1.0 release.

## What Changes

- **F5 runs the program with the debugger, and Ctrl+F5 without it** (user, 2026-12-21). A program that never stops looks
  as it does today.
- **Breakpoints**: a click in the margin, or F9. They move with the text, and are there again after a restart.
- **Stopping**: at a breakpoint, at the line where a runtime error happens, with Pause, or at the first line (F10 or F11
  when no program runs).
- **Going on**: Continue (F5), Step Over (F10), Step Into (F11), Step Out (Shift+F11), Run to the Cursor (Ctrl+F10).
- **What the program holds**: the variables of each SUB on the call stack, a watch list, and the value under the mouse. A
  value can be changed.
- **The window while a program is stopped**: a Debug menu, the debugger's buttons on the toolbar, Call Stack and
  Breakpoints on the left, Variables and Watch on the right.
- **Check the Installation** checks the debugger too.

Not in this change:

- **The Immediate tab**, and expressions such as `x + 1` in Watch. They need an evaluator of BASIC in `qb64rust dap`,
  which is a change in QB64Rust. The tab is the next change of step 3, after the evaluator.
- Conditions, hit counts and log messages on a breakpoint, stopping when a variable changes, and setting the next line.
  `qb64rust dap` has them, but study 01 does not list them.
- QB64pe's debugger keys (F7, F8). They come with the key sets of step 4.

## Capabilities

### New Capabilities

- `breakpoints`: setting, showing, listing and keeping the lines where a program stops.
- `debug-session`: running a program with the debugger, what stops it, stepping, and the call stack.
- `program-values`: the variables, the watch list and the value under the mouse while a program is stopped, and changing
  a value.

### Modified Capabilities

- `running`: F5 and Ctrl+F5 no longer do the same.
- `program-console`: closing the IDE ends a program that runs with the debugger, also one with its own window.
- `window-layout`: the Debug menu, the toolbar while a program is stopped, and the new tabs of the left and right panels.
- `health-check`: the debugger is one more part.

## Impact

- **This repo.** New modules for the adapter's client, the debug session, the breakpoints and the values. Changes in
  `src\running.rs`, `src\program.rs`, `src\compiler.rs`, `src\layout.rs`, `src\menus.rs` and `src\health.rs`. The IDE's
  data folder gains `breakpoints.json`, and `programs.json` gains each program's watch list.
- **QB64Rust.** Nothing has to change: release 0.11.0, which the installer carries, has all that is used.
- **Dependencies.** None are added.
- **The user's files.** F5 leaves a debug build beside the program: a larger executable, and `<name>.exe.debug.json`. Build
  Only and Ctrl+F5 write the plain one again.
- **Documents.** `README.md`, `CHANGELOG.md` and study 01 §5 to §8 and §12.
