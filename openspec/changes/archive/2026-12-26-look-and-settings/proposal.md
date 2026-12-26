# Proposal

## Why

The window has the library's own light or dark colors and one size of text. Someone who wants larger text, or the blue
screen of QuickBASIC, cannot have it. The settings there are must be written by hand into `settings.json`. The colors of
the code come from a list of keywords in the IDE, against rule 8 of study 01: the IDE holds no second copy of what
QB64Rust knows. Study 01 puts all of this in step 1 (`docs\studies\01-the-ide.md` §6 and §8, change 8).

## What Changes

- **Four choices of colors**: as Windows, light, dark, and classic blue.
- **The size of the text** can be changed by key, by menu and in the settings.
- **A settings form** in the right panel holds the colors, the size, tidying and the history's limits. A change holds at
  once.
- **Expand Selection and Shrink Selection** grow the selection to the expression, the statement and the block around it,
  and take that back.
- **The colors of the code come from QB64Rust's language server.** The IDE's list of keywords goes.

Not in this change: sets of keys and changing a key (step 4), choosing the font, and colors of one's own.

## Capabilities

### New Capabilities

- `look`: the colors of the window and the size of the text.
- `settings`: the form, and the file behind it.

### Modified Capabilities

- `editing`: the colors of the code come from the server; the selection can grow.
- `window-layout`: Settings is a tab of the right panel; two more commands in the Edit menu.

## Impact

- **This repo.** New modules `src\settings.rs`, `src\look.rs`, `src\settings_form.rs` and `src\selecting.rs`, and the
  themes in `src\themes.json`. `src\highlight.rs` loses its keywords.
- **QB64Rust.** Its language server answers `textDocument/semanticTokens/full` and `textDocument/selectionRange`. With a
  `qb64rust` of 0.10.0 or older the code has no colors.
- **Dependencies.** None are added.
- **Documents.** `README.md` and study 01 §6 to §9.
