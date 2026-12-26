# Proposal

## Why

The Help tab shows one page: that of the word under the cursor. Who does not know the word finds nothing, and QB64Rust's
tutorial, cookbook and topic guides are not in the IDE at all. An example on a page can only be typed over by hand. Study
01 puts these in step 1 (`docs\studies\01-the-ide.md` §6 and §8, change 7).

## What Changes

- **The whole help is in the Help tab**: a page of contents, every word from A to Z, the tutorial, the cookbook, the
  topic guides and the chapters of the reference. Links between pages work, with ◂ and ▸ to go back and forward.
- **A search box** looks through every word and every page as the user types.
- **An example can be used**: Run this example, Open as a new program, and Put it in my program.
- **Hover and completion say where a word comes from**: QuickBASIC 4.5, QB64pe or QB64Rust.
- **The installer carries the guide** beside the reference.

Not in this change: colors in the examples' code, and a page that opens in a tab of its own.

## Capabilities

### New Capabilities

- `help-examples`: running an example of a help page, opening it, and putting it into the program.

### Modified Capabilities

- `help`: contents, index, search, links, and going back.
- `editing`: hover and completion name a word's origin.
- `installer`: the help it carries.

## Impact

- **This repo.** New modules `src\book.rs` (what the pages say and where links lead) and `src\help.rs` (the tab).
  `installer\build.py` takes `docs\guide` and all of `docs\reference` from QB64Rust.
- **QB64Rust.** Its language server says in the hover and in completion where a word comes from. The list of origins is
  in `tools\reference\words.toml` there.
- **Dependencies.** None are added.
- **Documents.** `README.md`, `installer\README.md`, and study 01 §6 to §8.
