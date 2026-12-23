# Proposal

## Why

The IDE shows errors, completion and definitions, but it cannot move around a large program or change it safely.
`qb64rust lsp` already answers what is needed: the program's SUBs, renaming, uses, parameters, fixes and formatting
(`docs\studies\01-the-ide.md` §8, change 4 of step 1). This is the first half of that change, the part that rests on
the server.

## What Changes

- **The SUBs list**, in the left panel, which nothing opened until now: every SUB and FUNCTION of the open programs,
  under the file each is in, with a box to find one by typing.
- **Rename** a name in every file of the program, open or not. A renamed file is changed in its tab and not saved, so
  Undo takes it back.
- **Find all uses** of a name, listed with their lines in a new Find Results tab at the bottom.
- **The parameter hint**: the form of the SUB, FUNCTION or statement being typed, with the current argument in bold.
- **Quick fixes** at the cursor, in a menu: today adding an `$EXTENSIONS` line, putting each statement on its own line,
  and turning a one-line `IF` into a block.
- **Format** the file in front, as `qb64rust.toml` says.
- **A save runs the server's whole check.** Until now a save told the server so in a way it ignores, and errors that
  only the whole check finds showed at the build. The `$EXTENSIONS` fix needs such an error.

Not in this change: tidying each line, comment and uncomment, the closing line of a block, and snippets. They are the
second half, `typing-aids`. Also not: formatting a selection, and a list of files in the left panel (step 4).

## Capabilities

### New Capabilities

- `sub-list`: the SUBs and FUNCTIONs of the program in the left panel, and going to one.
- `code-changes`: rename, quick fixes and format: changes of the code that the language server works out.

### Modified Capabilities

- `editing`: the parameter hint, finding all uses, and the whole check at a save.
- `window-layout`: the Edit, Search and View menus gain the commands; SUBs opens on the left, Find Results at the
  bottom.

## Impact

- **This repo.** New modules `src\tools.rs` (the commands) and `src\edits.rs` (applying the server's edits to a text).
  `src\providers.rs` gains requests with more parameters.
- **QB64Rust.** Nothing changes there.
- **Dependencies.** None are added.
- **Documents.** `README.md`, study 01 §6 to §8 and `docs\DECISIONS.md`.
