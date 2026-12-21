# Design

## Context

See proposal.md for why. The prototype is a Rust program on `gpui-kit` 1.0.0 (gpui 0.3.0). QB64Rust's language
server, `qb64rust lsp`, takes whole documents (`TextDocumentSyncKind::FULL`), counts columns in UTF-16, and
has one request of its own that this window uses: `qb64rust/helpPage`, which answers the address of a word's
reference page. Its build, `qb64rust <file> -o <exe>`, prints `file:line:column: error|warning|note: text`
and ends with status 0, 1 or 3 (QB64Rust's `docs\MANUAL.md`).

## Goals / Non-Goals

**Goals:**
- Answer study 72's four questions with as little code as can answer them.
- Keep the window's logic apart from what can be tested without a window: the protocol, the compiler's output,
  the colors.

**Non-Goals:**
- The debugger, rename, signature help, formatting, the outline, code actions.
- Code page 437 files, the toolchain download, installers.
- Linux and macOS in this change: question 3's Linux half is a task of its own, after Windows works.

## Decisions

**D1. The editor is `gpui-kit`'s `Editor`, fed through its provider traits** (`src/providers.rs`). The library
has no language server client. It has one trait per feature (`CompletionProvider`, `HoverProvider`,
`DefinitionProvider`, `DocumentRangeSemanticTokensProvider` and others) whose methods give a task that ends in
the `lsp-types` value. So each trait is a few lines that send the request and read the answer, and
`ServerProviders` holds them all. Diagnostics are not a trait: the window fills the editor's `DiagnosticSet`
when the server publishes them (`Ide::show_diagnostics`, `src/app.rs`). This is the answer to the first half
of question 1. The library has no rename and no signature help trait, so those two would be the window's own.

**D2. A small client of our own, not a crate** (`src/lsp_client.rs`). It starts the server, writes and reads
`Content-Length` messages on a thread, and hands each answer to the channel of its request. About 150 lines.
Alternatives: `async-lsp` or `tower-lsp`'s client side. Not taken: each brings an async runtime the window
does not otherwise need, and the protocol part is small enough to test whole (`lsp_client::tests`).

**D3. The whole text is sent on each change** (`Document::sync`), because the server takes whole documents
only. A change is sent only when the text differs from the last one sent; the server waits 100 ms after the
last change before it parses.

**D4. Colors come from a stand-in, not from the server** (`src/highlight.rs`). The server has no
`textDocument/semanticTokens`, and there is no Tree-sitter grammar for QB64. The stand-in tells comments,
strings, numbers and about 70 keywords apart, and gives them to the editor as semantic tokens, the same path
the server's tokens would take later. This is the answer to question 2 for now: semantic tokens from the
server, a QB64Rust change, rather than a Tree-sitter grammar, so that the colors come from the compiler's own
lexer. Alternative: a Tree-sitter grammar for QB64, a second grammar of the language to keep in step.

**D5. Help is read from the reference's own Markdown** (`read_page`, `src/app.rs`). The server names the page
(`qb64rust/helpPage`), and the window reads `<name>.md` from `docs\reference\entries` and shows it with the
library's `TextView::markdown`, without the `<!-- src: … -->` lines. If the file is not found it gives the
page's address on the website.

**D6. A new program lives in the temporary folder until it is saved** (`untitled_path`, `src/app.rs`), so that
the server and the compiler always have a file, and F5 never asks for a place first.

**D7. Where the compiler is found** (`find_compiler`, `src/compiler.rs`): the variable `QB64RUST`, then `PATH`,
then `..\QB64Rust\target\release`. The same for the pages with `QB64RUST_REFERENCE`.

**D8. Rust 1.100.1, pinned in `rust-toolchain.toml`.** gpui 0.3.0's macros use `str::trim_prefix`, which Rust
1.99 does not have. QB64Rust pins 1.99.1; the two repositories build with different toolchains.

## Risks / Trade-offs

- [`gpui-kit`'s 1.0 is a week old, and gpui is before 1.0] → The prototype pins `gpui-kit = "1"` and records
  any API change it meets in this design.
- [Diagnostics come only from the server's own timing] → The status line follows them; a build's messages
  replace them in the list until the next change.
- [The whole text on each keystroke] → Fine at the sizes of a beginner's program; measure with a large one
  before a product (task 4.3).
- [A file in code page 437 shows replacement characters] → Out of scope; QB64Rust's server already reads
  CP437 (`qb64rust/documentEncoding`), so a later change asks it.
