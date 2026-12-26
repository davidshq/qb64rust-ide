# Proposal

## Why

The IDE has one way to use the compiler: F5 builds and starts. A console program then opens a console window that
closes when it ends, so its last text is gone. Nothing gives a program its command line, looks for errors without a
build, or ends a program that hangs. Study 01 puts these in step 1 (`docs\studies\01-the-ide.md` §6 and §8, change 6).

## What Changes

- **Build Only** (Ctrl+Shift+B) and **Check Without Building** (Ctrl+F7) in the Run menu.
- **A console program runs in the Output tab**: its text appears there, and a box under it takes what the user types.
  Console in Its Own Window in the Run menu gives a program its window back.
- **Stop** (Shift+F5) ends the program, in the Run menu and on the toolbar while one runs.
- **Command Line** in the Run menu: what the program reads with `COMMAND$`, kept for each program.
- **The scratch program** in the File menu: one program that is always there for trying things out, and saves itself.

Not in this change: a terminal that a program can draw on, stopping a build, and the debugger (step 2).

## Capabilities

### New Capabilities

- `program-console`: a console program in the Output tab, its input, and Stop.

### Modified Capabilities

- `running`: checking, building only, the command line, and what the Output tab holds.
- `program-files`: the scratch program.
- `window-layout`: when the Output tab opens, and Stop on the toolbar.

## Impact

- **This repo.** New modules `src\program.rs`, `src\run_options.rs` and `src\running.rs`; the last takes over the code
  for building and running from `src\app.rs`. The IDE's data folder gains `programs.json` and `scratch\scratch.bas`.
- **QB64Rust.** A console program's prompt reaches a pipe before the program waits for its answer, and the language
  server says how the strings of a program are encoded.
- **Dependencies.** None are added.
- **Documents.** `README.md`, and study 01 §6 to §8.
