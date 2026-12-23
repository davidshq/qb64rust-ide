# Design

The library's behavior was read from its source (`gpui` 0.3.0, `gpui-base` and `gpui-component` 1.0.0), and the
server's answers were asked of the built `qb64rust lsp`, both on 2026-12-23.

## Context

What the server does that the window must allow for:

- **`workspace/symbol` lists every program with an open file**, with their include files, open or not. It does not say
  which program a symbol belongs to. It answers from the last parse, so it is empty before the first one.
- **`textDocument/rename` gives edits for files that are not open.** It refuses with a reason, such as "`total` is
  already the name of `total`, which a use of `greet` can see".
- **A format that cannot be made is not an error**: the answer is an empty list, and a `window/showMessage` before it
  says why. The IDE ignored `window/showMessage` until now.
- **`textDocument/didSave` is ignored.** The whole check runs only on the request `qb64rust/check`. While typing, the
  server reports only the parser's errors.
- **Columns are UTF-16 units**, while the editor's positions count characters. They differ after an emoji.

What the library has: a menu for code actions, on Ctrl+., with the provider left to us. It has no parameter hint and no
rename box. Its `apply_lsp_edits` makes one Undo step of each edit.

## Goals / Non-Goals

**Goals:** a change of several files is made whole or not at all; each file takes it back with one Undo; and every
refusal is said in the server's words.

**Non-Goals:** one Undo for all files of a rename; formatting a selection; moving a SUB by dragging it.

## Decisions

**D1. F2 is Rename, and Ctrl+Shift+O opens the SUBs list.** Study 01 disagrees with itself: §5 gives F2 to Rename, and
§6 gives it to the SUBs list, as QB64pe does. The user's ruling of 2026-12-21 is "default keys should be today's common
ones", and F2 is Rename in VS Code. The other keys are VS Code's on Windows too: Shift+F12 for all uses, Ctrl+. for a
quick fix, Shift+Alt+F for format, Ctrl+Shift+Space for the parameter hint
(<https://code.visualstudio.com/docs/reference/default-keybindings>). QB64pe's F2 belongs to the QB64pe key set of
step 4. The user confirmed it on 2026-12-23.

**D2. The SUBs list shows all open programs, grouped by file.** The program of the file in front comes first: its main
file, then its other files known to be open. The rest follow by name. *Alternative:* only the program in front. Not
taken now: for an include file that is not open, the server does not say whose it is. A parameter of `workspace/symbol`
in QB64Rust could.

The list is asked for again after each parse, which the server's diagnostics announce, 100 ms after the last of them,
because a parse announces each file. It is not asked for while the panel is closed.

**D3. A rename opens the files it changes.** When the answer names files that are not open, the IDE opens them behind
the file in front and asks again. The second answer is then about texts the IDE holds, in their own encodings; the
server reads a file that is not open as code page 437. *Alternative:* writing the closed files directly. Not taken: it
cannot be undone, and it saves something the user has not seen.

**D4. Edits are applied only to the text they were made for.** Each request notes the text of every open file. When a
file to change has another text at the answer, nothing is changed and the user is told. All new texts are worked out
before the first is put in place.

**D5. One Undo per file.** `src\edits.rs` works out the whole new text, then only the part between the first and the last
difference is replaced, in one step. The cursor keeps its place in the code: it moves with the text around it, and
inside a replaced part it keeps its line and its distance from the line's first word. The scroll position is kept.
The library's Undo leaves the replaced part selected, so that the next key would replace it. The IDE therefore notes
each part it replaced, and after an Undo puts the cursor back where it was.

**D6. The question for the new name is a bar above the code**, like Go to Line, with the name selected. A refusal is
shown in the bar, which stays open for another name.

**D7. The parameter hint follows the server's own triggers**: it is asked for after `(`, `,` or a blank is typed, and on
Ctrl+Shift+Space. While it is shown, each move of the cursor asks again, and no answer closes it. Esc closes it and does
nothing else; with the completion list open, Esc is the list's. It is drawn above the line, since the completion list
opens below it. Inside a string the server gives no form, on purpose, so the hint is closed there until the next comma.

**D8. A save asks for `qb64rust/check`.** Its diagnostics arrive as the others do. The next key's parse replaces them
with the parser's, which is what the server does for VS Code too.

**D9. What the server says with `window/showMessage` goes to the status line**: an error as a problem, the rest as a
note.

## Risks

- *The hint gets in the way.* It appears after `PRINT ` too, since the server knows forms of `PRINT`. Esc closes it until
  the next `(`, `,` or blank. To be judged by the user at the real window.
- *A rename opens many tabs.* A name used in 20 files leaves 20 tabs with unsaved changes. Save All writes them.
