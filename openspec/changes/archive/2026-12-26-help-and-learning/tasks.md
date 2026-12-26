# Tasks

Standing rules: QB64Rust's `AGENTS.md`. The window tests use a small help of their own, which `src\book.rs` writes.

## 1. The pages

- [x] 1.1 Read the contents, the index, the words and the pages, and follow links between them (design D1, D2); verify by
  unit tests in `src\book.rs`
- [x] 1.2 The Help tab with its buttons, the Help menu's commands, back and forward (design D7); verify by a window test
  of each scenario
- [x] 1.3 The search (design D3); verify by unit tests of the order, and by window tests

## 2. The examples

- [x] 2.1 Run, open and put in (design D4 to D6); verify by a window test of each scenario, with a stand-in compiler

## 3. Where a word comes from

- [x] 3.1 QB64Rust's language server names the origin in the hover and in completion; verify by its own tests

## 4. The installer

- [x] 4.1 `build.py` takes the two folders; verify by `installer\test_build.py`
- [ ] 4.2 Build the installer again, install it in Windows Sandbox and open the tutorial there; then bring the size table
  of `installer\README.md` up to date. It waits for the QB64Rust release that has the origins:
  an item of `docs\TODO.md` since the archiving

## 5. Checks of the whole

- [x] 5.1 Run `cargo fmt --check`, `cargo clippy --all-targets` and `cargo test`; verify all three end clean
- [x] 5.2 Drive the IDE with the built `qb64rust` through gpui-kit's driver: the menu, the contents, a search, a chapter
  with its picture, the index, a word's page with its example; verify by screenshots
- [x] 5.3 Update `README.md` and study 01 §6 to §8

## Workflow follow-up

- Archive the change once the user has looked at the window.
