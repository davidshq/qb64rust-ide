# Proposal

## Why

QB64Rust's study 72 recommends an IDE of its own beside the VS Code extension, and a native prototype first:
Rust on gpui, with the code editor of `gpui-kit` (user, 2026-12-21: "build the gpui prototype in a new repo").
The study cannot choose between that and a web shell until four questions are answered, and only a running
window answers them (study 72 §9 step 2):

1. Does the library's editor show diagnostics, completion, hover and rename from `qb64rust lsp`, and how are
   they connected?
2. How is BASIC colored?
3. Does it build and behave on Windows and on Linux? How large is it, and how fast does it open?
4. Can a help page be shown beside the code?

## What Changes

- A new program, `qb64rust-ide`: one window with the code editor, a Run button, a help pane, a list of the
  build's problems and one status line.
- It starts `qb64rust lsp` and shows its diagnostics, completion, hover and go to definition in the editor.
- F5 saves the program, builds it with `qb64rust` and starts it. A program never saved can be run.
- F1 shows the language reference's page of the word under the cursor, beside the code.
- New, Open and Save.
- A short report in QB64Rust's study 72 of what the prototype answered.

## Capabilities

### New Capabilities

- `editing`: the program's text in the editor, with the language server's diagnostics, completion, hover and
  go to definition, and colors.
- `running`: building and starting the program from the window, and showing the result in the status line
  and the list of problems.
- `help`: the reference's page of a word beside the code.
- `program-files`: new, open and save, and where a program lives before it is saved.

### Modified Capabilities

None: the repository is new.

## Impact

- A new repository, `..\qb64rust-ide`, with the dependency `gpui-kit` 1.0 and Rust 1.100.1, which gpui 0.3.0
  needs.
- Nothing changes in QB64Rust. The prototype needs a built `qb64rust` and reads its reference's pages from
  `docs\reference\entries`.
- QB64Rust's `docs\LAYOUT.md` gets a row for the new folder, and study 72 gets the findings.
