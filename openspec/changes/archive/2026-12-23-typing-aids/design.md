# Design

The library's behavior was read from its source (`gpui-base` and `gpui-component` 1.0.0) and tried in the real window
with the built `qb64rust lsp`, on 2026-12-23.

## Context

- **Rule 8 of study 01**: the IDE holds no second copy of what QB64Rust knows about BASIC. So which line closes a block,
  the snippets and how a line is laid out come from the server. Only commenting is worked out here.
- **A comment can be a command.** QB64 reads `'$INCLUDE:'turn.bm'` as a command, with blanks before the `$` too.
- **The library says nothing when an entry of the completion list is chosen.** It only makes the edit.
- **The server formats a whole program or nothing.** One syntax error anywhere, and a range is refused too.

## Goals / Non-Goals

**Goals:** nothing that is added or changed unasked costs more than one Undo; a slow answer never overwrites what was
typed meanwhile.

**Non-Goals:** closing a block when the text is pasted; tidying lines the user did not type in.

## Decisions

**D1. One key both ways.** When every line that is not blank is a comment, Ctrl+/ takes the marks away; else it adds
one to each. The marks stand in one column, that of the line with the least indent. The selection stays on the same
code. Ctrl+/ is VS Code's key.

**D2. Commands are code.** A line `'$INCLUDE:…` counts as code, so commenting it gives `' '$INCLUDE:…`. A line that starts
with `$`, such as `$IF`, gets `''`, since one `'` would leave it a command.

**D3. The closing line is the protocol's `textDocument/onTypeFormatting`**, asked after Enter. The server parses the
document alone and adds the closing line only when the parser then reports fewer errors. It takes the letter case of
the block's first word, and the cursor's line is indented by one level. *Alternative:* a table of openers and closers
in the IDE. Not taken: it would be the second copy rule 8 forbids, and it could not tell a closed block from an open one.

**D4. An answer that comes late.** What was typed in the cursor's line meanwhile stays, and the closing line goes below
it. If anything else changed, or Undo took the Enter back, nothing is added. Nor is it once that line was ended too:
in a very large program the answer takes seconds, and the user may have closed the block.

**D5. The snippets are the VS Code extension's**, which the server gives out (`qb64rust/snippets`), so there is one list.
They are offered only for a word that is alone in its line. A snippet comes first in the list when its word is typed in
full, and after the names before that.

**D6. A chosen snippet is known by its edit**: one that puts an offered text at the offered place. Tab and Shift+Tab then
go through its places. A name that stands in two places is typed in both at once. Esc, a move of the cursor out of the
place, or an edit across its edge ends the filling in.

**D7. Tidying asks for the lines typed in and left.** They are noted, and asked for when the program has no syntax error.
Until then they wait, and each parse without an error asks again. So they do when the server refuses, since the errors
known can be those of an older text, or an include file can have one. The added closing line is noted too.
Of the answer only the noted lines are used. Undo and Redo clear the notes: tidying a line again would take away what
Undo gave back.
The server's reason for a refusal is not shown, since the user asked for nothing.

**D8. The setting is `"typing": { "tidy_lines": true }`** in `settings.json`, the file the history's settings are in. The
other three have no setting.

**D9. A name typed in full closes the completion list**, unless it is a snippet's word. Else Enter after
`IF x THEN` chose `THEN` from the list, gave no new line, and no block was closed. This was found in the real window.

## Risks

- *`DO` and Enter gives the snippet* `DO … LOOP UNTIL condition`, not a plain `DO … LOOP`, since `do` is a snippet's word.
  Esc before Enter gives the plain block. To be judged by the user at the real window.
- *Enter after a short new name can choose a longer one*: `SELECT CASE i` in a SUB that has no `i` yet offers `IF`. Esc
  closes the list.
- *A closing line too many.* When a block of the same kind around the new one lacks its own closing line, the parser
  counts one error fewer with ours, though the user meant to type it. One Undo takes it back.
- *Enter after the first line of a block that is closed already* does not indent the new line.
