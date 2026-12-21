# qb64rust-ide

An IDE for [QB64Rust](https://github.com/davidshq/QB64Rust), for anyone who writes BASIC. Today it is a
prototype: one window with an editor, a Run button, help beside the code and the errors in one place. It is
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
- **Run** (F5 or the button): saves the program, builds it with `qb64rust`, and starts it. The build's errors
  are listed above the status line; a click on one goes to its line.
- **Help** (F1 or the button): the language reference's page of the word under the cursor, beside the code.
- **New** (Ctrl+N), **Open** (Ctrl+O), **Save** (Ctrl+S). A new program can be run before it is saved: it
  lives in a file of its own in the temporary folder until then.

## Running it

It needs a built `qb64rust` and, for help, the reference's pages. It looks for them in this order:

1. The compiler named by the variable `QB64RUST`, else the first `qb64rust` on `PATH`, else
   `..\QB64Rust\target\release\qb64rust.exe`, a checkout of QB64Rust beside this repository.
2. The reference's pages in the folder named by `QB64RUST_REFERENCE`, else `..\QB64Rust\docs\reference\entries`.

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
and the choice of completions. The window itself has no tests yet. It was checked by hand through gpui-kit's
driver: `cargo build --features driver`, then the debug build started with `GPUI_KIT_DRIVER=stdin` takes keys,
text, pointer moves and screenshots from a script on its standard input. The driver cannot reach the system's
file dialogs: they were filled in through Windows UI Automation and window messages. A window started by the
driver is never the active one, and on Windows a file dialog then opens, and its answer arrives, only at the
next key the driver sends. In a window started as a user starts it, a real Ctrl+S opened the dialog in 202 and
464 ms (2026-12-21).

## License

MIT, as QB64Rust.
