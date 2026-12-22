# qb64rust-ide

An IDE for [QB64Rust](https://github.com/davidshq/QB64Rust), for anyone who writes BASIC. Today it is a
prototype: one window with a menu bar, an editor, a Run button, help beside the code and the errors in one
place. It is
native Rust, drawn by
[gpui](https://github.com/zed-industries/gpui) with the code editor of
[gpui-kit](https://github.com/longbridge/gpui-component).

It began as the prototype that QB64Rust's study 72 ("An IDE of our own", in its `docs/studies/archive/`)
recommends, and it answered that study's questions. It has no release yet. Who the IDE is for, what it looks
like, its whole feature list and the order it is built in: `docs/studies/01-the-ide.md`, with mockups in
`docs/studies/01-mockups/index.html`. Its decisions: `docs/DECISIONS.md`.

## What it does

- **Edit** a program, with line numbers, folding, and colors for keywords, strings, numbers and comments.
- **Errors as you type**, underlined, from QB64Rust's own language server (`qb64rust lsp`). The status line at
  the bottom says "OK" or shows the first error.
- **Completion, hover and go to definition**, from the same server.
- **A menu bar** with every command and its key: File, Edit, View, Run and Help.
- **Run** (F5, Ctrl+F5 or the button): saves the program, builds it with `qb64rust`, and starts it. Until
  there is a debugger, F5 and Ctrl+F5 do the same. A build that reports errors or warnings opens the Problems
  tab at the bottom; a click on one goes to its line. The Output tab (View, Output) holds everything the last
  build printed.
- **Help** (F1 or the button): the language reference's page of the word under the cursor, in the panel on the
  right. Help, About gives the version and the compiler in use.
- **Panels**: Help on the right, Problems and Output at the bottom. Each opens when it has something to show
  or is chosen in the View menu, closes with its ✕ or with Esc, and keeps the size it was given while the IDE
  runs.
- **New** (Ctrl+N), **Open** (Ctrl+O), **Save** (Ctrl+S), **Save As** and **Exit**, in the File menu. A new
  program can be run before it is saved: it lives in a file of its own in the temporary folder until then.

## Running it

It needs a built `qb64rust` and, for help, the reference's pages. It looks for them in this order:

1. The compiler named by the variable `QB64RUST`, else `qb64rust\qb64rust.exe` in the IDE's own folder (where
   an install puts it), else the first `qb64rust` on `PATH`, else `..\QB64Rust\target\release\qb64rust.exe`, a
   checkout of QB64Rust beside this repository.
2. The reference's pages in the folder named by `QB64RUST_REFERENCE`, else `reference\entries` in the IDE's own
   folder, else `..\QB64Rust\docs\reference\entries`.
3. A `toolchain` folder in the IDE's own folder, if there is one and `QB64RUST_TOOLCHAIN_ROOT` is not set, is given
   to the IDE's own compiler as that variable. Any other compiler, and the IDE's own without that folder, finds its
   own toolchain.

Then:

```
cargo run --release
```

The first build compiles gpui and takes several minutes. It needs Rust 1.100 or later, which
`rust-toolchain.toml` pins.

## What is not done

- The debugger. QB64Rust has a debug adapter (`qb64rust dap`); this window has no breakpoints or variables yet.
- The colors come from a short list of keywords in `src/highlight.rs`, not from the server. The server does
  not answer `textDocument/semanticTokens` yet, and there is no Tree-sitter grammar for QB64. The editor
  paints colors and error underlines only for a language with a grammar, so `qb64` borrows gpui-kit's JSON
  grammar with no highlights of its own.
- Rename, signature help, formatting, the outline and code actions, which the server has.
- Files in code page 437: a byte above 127 is shown as a replacement character.
- The first build's toolchain download. If the C++ toolchain is missing, the build's error says so; run
  `qb64rust toolchain install` once.
- Linux: it builds and its window opens in WSL (Ubuntu 24.04), but the server and a build have not been tried
  there. macOS has not been tried.

## Tests

```
cargo test
```

The tests cover the server's message format, the reading of the compiler's output, the colors, the help page
and the choice of completions.

The window has tests of its own in `src/window_tests.rs`. They open the real window headless, through
gpui-kit's test support, and drive it with clicks and keys: the menus, the panels, Esc, Save, Save As, Open,
Problems and Output. They need no `qb64rust` and open no file dialog: the window is given a setup with no
compiler and dialogs that answer at once (`src/setup.rs`). `src/library_tests.rs` checks that gpui-kit's menu
bar and tab bar still work headless.

The screenshot tests in `src/screenshot_tests.rs` draw the same window to an image, with no screen, and check
what only a picture shows: where things are drawn, and that text is drawn at all. Each saves its picture in
`target/screenshots/`. gpui draws to an image only on macOS and Linux, so on Windows the tests give it wgpu's
renderer and text system, as gpui's Linux build uses; the IDE itself draws with Direct3D 11 and DirectWrite.
The pictures show the IDE's layout with text measured by another text system, so what is sized by its text,
such as a button or a tab, can be a few pixels off from the real window. The first build of the tests
compiles wgpu, about eight minutes on this machine.

What those tests leave out, the language server, a real build and the system's file dialogs, is checked by
hand through gpui-kit's driver: `cargo build --features driver`, then the debug build started with
`GPUI_KIT_DRIVER=stdin` takes keys, text, pointer moves and screenshots from a script on its standard input.
The driver cannot reach the system's file dialogs: they were filled in through Windows UI Automation and
window messages. A window started by the driver is never the active one, and on Windows a file dialog then
opens, and its answer arrives, only at the next key the driver sends. In a window started as a user starts it,
a real Ctrl+S opened the dialog in 202 and 464 ms (2026-12-21).

## Installer

`installer\` builds a Windows installer with Inno Setup 7: `python installer/build.py`. It holds the IDE,
QB64Rust's compiler and libqb from its release zip, the reference's pages and the C++ toolchain, 90.7 MB in all,
and installs them for the current user with no administrator prompt and no network. `installer\README.md` says
how to build it, how to try it in Windows Sandbox, and what was measured. It is not released yet.

## License

MIT, as QB64Rust.
