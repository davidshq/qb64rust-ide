# Tasks

Standing rules: QB64Rust's `AGENTS.md`. The window tests answer for the server with `StandIn`; the real server is
asked in 5.2.

## 1. The server (QB64Rust)

- [x] 1.1 Answer `textDocument/onTypeFormatting` after Enter (design D3); verify by unit tests of each kind of block, of
  closed blocks and of lines that open none, and by a test of the running server
- [x] 1.2 Answer `qb64rust/snippets` (design D5); verify by a test of the running server

## 2. Comments

- [x] 2.1 Ctrl+/ and the Edit menu (design D1, D2); verify by unit tests with commands, blank lines and uneven indents,
  and by a window test of each scenario

## 3. The closing line and snippets

- [x] 3.1 The closing line at Enter (design D3, D4); verify by a window test of each scenario, a late answer among them
- [x] 3.2 Snippets in the completion list, and their places (design D5, D6); verify by unit tests of the places and by a
  window test of each scenario
- [x] 3.3 Close the completion list at a name typed in full (design D9); verify by a window test

## 4. Tidying

- [x] 4.1 Tidy the lines typed in and left, with the setting (design D7, D8); verify by a window test of each scenario

## 5. Checks of the whole

- [x] 5.1 Run `cargo fmt --check`, `cargo clippy --all-targets` and `cargo test`; verify all three end clean
- [x] 5.2 Drive the IDE with the built `qb64rust` through gpui-kit's driver: comments, closing lines, two snippets, and
  tidying on, off and with an error; verify by the saved files and by screenshots
- [x] 5.3 Update `README.md` and study 01 §6 to §8

## Workflow follow-up

- Archive the change once the user has looked at the window.
