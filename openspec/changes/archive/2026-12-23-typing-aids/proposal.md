# Proposal

## Why

The IDE says what is wrong with a program and can change it as a whole, but it does not help with the typing itself.
Study 01 puts four such helps in step 1 (`docs\studies\01-the-ide.md` §6 and §8, change 5). This is the second half of
what `code-tools` began.

## What Changes

- **Comment or Uncomment**, on Ctrl+/ and in the Edit menu: the selected lines, or the cursor's.
- **The closing line of a block** (`NEXT`, `END SUB` and so on) is added at Enter after the block's first line, when it
  is missing.
- **Snippets**: a short word alone in its line, such as `sub` or `select`, offers a block of code in the completion list.
  Tab goes through its places.
- **Tidying each line** as the cursor leaves it, off by default (user, 2026-12-21), with a setting in `settings.json`.
- **The completion list closes at a name typed in full**, so that Enter after `THEN` is a new line.

Not in this change: a form for the settings (change 8), snippets of the user's own, and expanding the selection to the
enclosing block (change 8).

## Capabilities

### New Capabilities

- `typing-aids`: commenting lines, the closing line of a block, snippets, and tidying each line.

### Modified Capabilities

- `editing`: when the completion list is shown.
- `window-layout`: the Edit menu gains Comment or Uncomment.

## Impact

- **This repo.** New modules `src\comment.rs`, `src\snippets.rs` and `src\typing.rs`.
- **QB64Rust.** Its language server answers `textDocument/onTypeFormatting` after Enter, and a new request
  `qb64rust/snippets`. Both come with the release after 0.9.0. With an older `qb64rust` the closing line and the snippets
  are missing, and nothing else changes.
- **Dependencies.** None are added.
- **Documents.** `README.md`, and study 01 §6 to §8.
