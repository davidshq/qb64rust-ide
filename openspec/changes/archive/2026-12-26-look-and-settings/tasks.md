# Tasks

Standing rules: QB64Rust's `AGENTS.md`.

## 1. The settings

- [x] 1.1 Read and write `settings.json` (design D3); verify by unit tests in `src\settings.rs`: a wrong value, a key it
  does not know, a file that cannot be read
- [x] 1.2 The form (design D1, D2); verify by window tests in `src\settings_tests.rs`

## 2. The look

- [x] 2.1 The three themes, and the choice of Windows (design D4, D5); verify by the unit tests of `src\look.rs` and by a
  window test with a restart
- [x] 2.2 The size of the text (design D6); verify by a window test of the keys and the menu

## 3. The code

- [x] 3.1 QB64Rust's language server answers semantic tokens and selection ranges; verify by its own tests
- [x] 3.2 The colors come from the server, and the keywords go (design D7); verify by a window test with a stand-in
- [x] 3.3 Expand and Shrink Selection (design D8); verify by a window test

## 4. Checks of the whole

- [x] 4.1 Run `cargo fmt --check`, `cargo clippy --all-targets` and `cargo test`; verify all three end clean
- [x] 4.2 Drive the IDE with the built `qb64rust` through gpui-kit's driver: the form, each theme, a large text; verify by
  screenshots
- [x] 4.3 Update `README.md` and study 01 §6 to §9

## Workflow follow-up

- Archive the change once the user has looked at the window.
