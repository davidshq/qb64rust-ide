# Tasks

Standing rules: QB64Rust's `AGENTS.md`.

## 1. Setup

- [x] 1.1 Create the repository `..\qb64rust-ide` with `Cargo.toml` (`gpui-kit` 1 with `tree-sitter`), the
  MIT `LICENSE`, `.gitignore` and `rust-toolchain.toml` (Rust 1.100.1, D8); verify a window with one label
  builds with `cargo build`
- [x] 1.2 Set up OpenSpec (`openspec init --tools claude`) with the project context in `openspec/config.yaml`;
  verify `openspec status --change prototype-window` lists the four artifacts
- [x] 1.3 Add the folder to `QB64Rust.code-workspace` and a row to QB64Rust's `docs\LAYOUT.md`; verify the
  workspace shows `qb64rust-ide`

## 2. The parts that need no window

- [x] 2.1 Write the language server client (`src/lsp_client.rs`, D2): messages, file addresses, answers and
  notifications; verify `cargo test lsp_client` passes its three tests
- [x] 2.2 Write the compiler's side (`src/compiler.rs`, D7): finding `qb64rust` and the pages, the build, its
  output read into messages (spec `running`, "A failed build lists its problems"); verify `cargo test compiler`
  passes its four tests
- [x] 2.3 Write the colors' stand-in (`src/highlight.rs`, D4); verify `cargo test highlight` passes its three
  tests

## 3. The window

- [x] 3.1 Connect the editor to the server through the provider traits (`src/providers.rs`, D1, D3); verify it
  compiles with no warning
- [x] 3.2 Write the window (`src/app.rs`): toolbar, editor, help pane, list of problems, status line, F5, F1,
  Ctrl+N, Ctrl+O, Ctrl+S (specs `editing`, `running`, `help`, `program-files`); verify `cargo build` has no
  warning and `cargo test app` passes its two tests
- [x] 3.3 Write `README.md`: what it does, how to run it, what is not done; verify its command runs as written
- [x] 3.4 Run the window on Windows with the release build of `qb64rust`, and go through each scenario of the
  four specs; verify each by a screenshot or by its visible result, and fix what fails
  - Checked by screenshots through gpui-kit's driver (2026-12-21): the underline and its fix, completion of
    `Greet`, hover of `PRINT`, the colors, no compiler, help on `PRINT`, a word with no page, no folder of
    pages, run before saving, a program that builds, Run pressed twice, an error in the program.
  - Fixed: no colors and no underline (the editor paints both only for a language with a tree-sitter grammar,
    so `qb64` borrows the JSON one, `highlight::register`); every name the server knows offered unfiltered
    (`providers::keep_matching`); "Running" kept after the program ended (`Ide::watch_program`); a `'` closed
    by a second `'`, as if it began a string (`highlight::register` sets the pairs to `()` and `""`); names
    offered inside a string or a comment (`providers::in_string_or_comment`).
  - Not reached by the driver, left for a person: the first save, a later save and Open (they go through the
    Windows file dialogs), and a failed C++ build.
  - Found in QB64Rust's server: `qb64rust/helpPage` answers from the last parse, so F1 pressed in the same
    moment as a change can give the page of the word that stood there before (`server.rs`, the request goes to
    `answer_parsed`; hover waits for the index). Completion likewise offers a new `SUB` only once the index
    after the change is built, as in VS Code.
- [x] 3.5 Run `cargo clippy --all-targets` and fix its findings, and lay the code out with `cargo fmt` at 120
  columns (`rustfmt.toml`, as QB64Rust's); verify clippy ends with no warning and `cargo fmt --check` with no
  diff

## 4. The study's answers

- [x] 4.1 Measure on Windows: the size of `target\release\qb64rust-ide.exe`, the time from start to a window
  that takes input, and the time of a release build from clean; verify the three numbers are in the report of
  4.4
  - Measured 2026-12-21 on the 8-core host: the exe is 29,754,880 bytes (28.4 MiB); the window appears
    1,084 ms after start the first time, then 357 and 347 ms; a release build from clean takes 6 min 14 s.
- [x] 4.2 Build and start it on Linux in WSL (question 3's other half); verify the window opens, or record
  what fails
  - Built 2026-12-21 in WSL's Ubuntu 24.04 with Rust 1.100.1: 12 min 15 s from clean, a 64,085,104-byte binary
    (not stripped). Downloads inside WSL failed (rustup's and cargo's, SSL errors), so Rust's installer and the
    crates (`cargo vendor`) came from Windows, and the build ran offline. It needed `libxkbcommon-x11-dev`,
    `libx11-xcb-dev`, `libvulkan-dev` and others beside what WSL had.
  - The window opens under WSLg and draws the toolbar, the editor and its text (screenshot). Mesa printed EGL
    warnings ("ZINK: failed to choose pdev") and gpui went on. Not tried: the server and a build on Linux,
    for want of a Linux `qb64rust` beside it.
- [x] 4.3 Type in a program of 5,000 lines and record whether the editor lags while the whole text goes to the
  server on each change (D3); verify the result is in the report
  - No lag measured (2026-12-21): in QB64Rust's `tests\corpus\screen\g12_game.bas` (5,085 lines), 20 keys
    each followed by a frame took 2,511 ms through the driver, against 2,485 ms in a one-line program; one
    step of 110 ms, the rest about 60 ms, which is the driver's own pace. Built with the profile `driver`
    (release optimization with debug assertions, which the driver needs).
- [x] 4.4 Write what the prototype answered into QB64Rust's study 72 §9, question by question, and what it
  means for the choice between F and D; verify each of the four questions has its answer and its evidence

## Workflow follow-up

- Archive the change once the user has read the report of 4.4.
