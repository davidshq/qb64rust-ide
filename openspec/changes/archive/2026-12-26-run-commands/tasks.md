# Tasks

Standing rules: QB64Rust's `AGENTS.md`. In the window tests the system's own shell is the program that runs.

## 1. The program and its console

- [x] 1.1 Start a program with its console on pipes, read its text and send it lines (design D3 to D5); verify by unit
  tests of the encodings, of `CLS`, of the limit, of the exit code and of Stop
- [x] 1.2 Show it in the Output tab with the box under it, and Stop (design D5, D8); verify by a window test of each
  scenario

## 2. The Run menu

- [x] 2.1 Build Only and Check Without Building (design D1, D2); verify by window tests with a stand-in compiler
- [x] 2.2 The command line and the console choice of each program (design D6); verify by unit tests of `programs.json` and
  by window tests, a restart among them

## 3. The scratch program

- [x] 3.1 Scratch Program in the File menu (design D7); verify by a window test of each scenario

## 4. Checks of the whole

- [x] 4.1 Run `cargo fmt --check`, `cargo clippy --all-targets` and `cargo test`; verify all three end clean
- [x] 4.2 Drive the IDE with the built `qb64rust` through gpui-kit's driver: a console program that asks and is given a
  command line, one that hangs, a check with a warning, a build; verify by screenshots
- [x] 4.3 Update `README.md` and study 01 §6 to §8

## Workflow follow-up

- Archive the change once the user has looked at the window.
