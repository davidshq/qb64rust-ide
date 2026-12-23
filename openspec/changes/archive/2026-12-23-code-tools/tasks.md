# Tasks

Standing rules: QB64Rust's `AGENTS.md`. The window tests answer for the server with `StandIn`; the real server is
asked in 5.2.

## 1. Applying the server's edits

- [x] 1.1 Write `src\edits.rs`: the new text from a list of edits in UTF-16 columns, the part that differs, and the
  cursor's new place (design D4, D5); verify by unit tests with an emoji before an edit, several edits in one line,
  overlapping edits, a whole-file edit and an insertion above the cursor
- [x] 1.2 Send positions in UTF-16 units and requests with more parameters from `src\providers.rs`; verify by a unit test
  of a position after an emoji

## 2. Moving around

- [x] 2.1 The SUBs list in the left panel (design D1, D2; spec `sub-list`); verify by a window test of each scenario
- [x] 2.2 Find All Uses and the Find Results tab (spec `editing`); verify by a window test of each scenario

## 3. Changing the code

- [x] 3.1 Rename, with the question above the code and files opened behind (design D3, D6; spec `code-changes`); verify
  by a window test of each scenario
- [x] 3.2 Format, and `window/showMessage` in the status line (design D9); verify by a window test of each scenario, a
  text changed before the answer among them
- [x] 3.3 Quick fixes in the editor's menu, resolved on choice (spec `code-changes`); verify by a window test of each
  scenario
- [x] 3.4 Ask for `qb64rust/check` at a save (design D8); verify by a window test of what is sent

## 4. The parameter hint

- [x] 4.1 Show, follow and close the hint (design D7; spec `editing`); verify by a window test of each scenario

## 5. Checks of the whole

- [x] 5.1 Run `cargo fmt --check`, `cargo clippy --all-targets` and `cargo test`; verify all three end clean
- [x] 5.2 Drive the IDE with the built `qb64rust` through gpui-kit's driver: the list, a rename across two files, all
  uses, the hint, both kinds of quick fix, format, and a format that is refused; verify each by a screenshot
- [x] 5.3 Update `README.md`, study 01 §5 to §8 and `docs\DECISIONS.md` (the split into `code-tools` and
  `typing-aids`); verify the line count against `wc -l` of `src\*.rs`

## Workflow follow-up

- Archive the change once the user has looked at the window.
