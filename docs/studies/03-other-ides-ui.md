# 03. What to take from VS Code and other popular IDEs

**Status:** answered in §5. The file browser and the window are built; "The user's choices" in §5 says what is not. §1 to §4
compare the IDE as it was before that. Written by Claude on 2026-12-29, at the user's request: "we should
also look for feature parity with vsc. we want ours to be more intuitive, but we should also take from vsc where
it makes sense, or from another popular ide … if there is anything obvious we could improve".

The recommendations are Claude's, and the panel is role-played by Claude. What VS Code, IntelliJ IDEA, Visual
Studio and Zed do was read in their documentation on 2026-12-29 (§6). None of them was run for this study. What
our IDE does was checked in its source.

## 1. Short answer

- **The file browser is where we are furthest behind**, and it is what the user ranks first. VS Code and Zed can
  make, rename, move and delete files in the tree, select several, and mark errors and changes on each row.
  Ours opens files.
- **Seven smaller things are worth taking soon** (§3). The debugger's conditional breakpoints are the cheapest:
  `qb64rust dap` has them already, and the IDE only has to ask for them.
- **We can be plainer than VS Code in five places** (§4), mostly because we know that every file is BASIC.

Ten of these are drawn side by side, as ours, as suggested and as in VS Code, in
`01-mockups\compare-vscode.html`. What the user chose there is in §5, and `01-mockups\window-like-vscode.html` draws
our IDE that way.

## 2. The file browser

| | VS Code | Others | Ours today | Take it? |
|---|---|---|---|---|
| Open at the start | Yes | | Yes, since 2026-12-29 | Done |
| The file in front is marked and in view | Yes, by default | Zed too. IntelliJ: off by default | Yes | Done |
| New file, new folder, rename, delete, copy and paste | Yes. Asks before a delete, and uses the recycle bin | Zed too, the name typed in the tree | No | **Yes, first** |
| Move by dragging | Yes, and asks first | Zed too | No | **Yes, and ask first** |
| Drop or paste files from the Explorer of Windows | Yes, copies them into the folder | | No | **Yes** |
| Undo of a move or a delete | Yes | | No | **Yes** |
| Filter by typing part of a name | Yes, on a key (`list.find`) | | No | **Yes, as a box that is always there** |
| Errors and Git state on a row, summed up on its folder | Yes | Zed: both, errors up to the parent folders | No | **Yes** |
| A click shows a file in a tab that the next click reuses | Yes, by default | Zed and Visual Studio too. IntelliJ: an option | No: each click adds a tab | **Yes** |
| Select several files | Ctrl and Shift with a click | Zed too | No | Yes, after the rest |
| The folders above stay at the top while scrolling | | Zed, by default | No | Later: only long trees need it |
| Folders that hold one folder on one row | Yes, by default | Zed, by default | No | No: BASIC programs are not nested that deep |
| Related files folded under one | An option, off by default | Visual Studio, IntelliJ | No | No, for the same reason |
| Open files listed above the tree | An option | IntelliJ: a view | No | No: the tabs say it |

**Before a delete, say who needs the file.** IntelliJ's Safe Delete searches for uses first. For us that is the
`$INCLUDE` and `IMPORT` lines, which mockup 11 of `01-mockups\projects-tests-changes.html` shows for a rename.

## 3. The rest of the window

| | Who has it | Ours today | Take it? |
|---|---|---|---|
| A condition, a hit count or a message on a breakpoint | VS Code | No, though `qb64rust dap` supports all three | **Soon** |
| Open a file by name on one key (Ctrl+P) | VS Code | No. The command list is planned | **Soon**, with the filter of §2 |
| Marks beside the line numbers for lines changed since the last commit | IntelliJ, on by default | No | **With Changes** |
| Commit only some of the changed lines | VS Code, IntelliJ | No | With Changes, as a second step |
| Commits and saved versions in one list | VS Code's Timeline | Saved versions only | **With Changes** (mockup 8) |
| A ▶ beside a test, and its error at the line | VS Code | No | **With Testing** |
| The first line of the SUB stays at the top while scrolling (Sticky Scroll) | VS Code, on by default | No | **Soon**: old BASIC has long SUBs |
| Save by itself | VS Code, an option | No, but unsaved text is never lost | No: §6c's rule already covers the fear |
| Where the cursor is, as folder › file › SUB (breadcrumbs) | VS Code | No | No: Sticky Scroll and the SUBs list say it |
| A small picture of the whole file (minimap) | VS Code | No | No: it takes width and says little |
| See a definition without leaving the line (Peek) | VS Code | No | Later: Go Back returns in one key |
| Panels dragged anywhere, floating windows | VS Code | No | No: decided on 2026-12-21, study 01 §5a |

## 4. Where we can be plainer

1. **A rename mends the program.** The IDE knows `$INCLUDE`, so it can offer to change the lines that name the
   file, in one step that can be undone.
2. **One tick for "goes into the commit".** VS Code has two lists, Changes and Staged Changes, and a file edited
   after it was staged is in both. A tick on the row, as in IntelliJ, says the same with one list.
3. **Words on the buttons.** VS Code switches its side bar with a column of icons. Our tabs say Files, SUBs and
   Changes.
4. **The program is marked.** VS Code's tree knows files, not programs. Ours can say which file Run starts, and
   which files belong to it.
5. **The filter is a box in sight**, not a key to know.

## 5. The panel, and the questions

- **Pragmatic engineer:** build §2 to "a tab that the next click reuses" as one change. It is what a person coming
  from VS Code misses within a minute.
- **QB64 engineer:** the mending of `$INCLUDE` lines is worth more than any of the marks. Moving a `.bm` file by hand
  breaks a program, and people avoid tidying because of it.
- **Compiler engineer:** the lines that name a file must come from the language server, not from a text search in the
  IDE (rule 8 of study 01). That is a new request in `qb64rust lsp`.
- **Rust engineer:** Sticky Scroll and marks beside the numbers depend on what the editor of `gpui-component` lets us
  draw. Neither was checked.
- **Test engineer:** a delete and a move are tested against a scratch folder, and the recycle bin behind a stand-in, as
  the dialogs are.
- **UI designer** (added, since the subject is the window): take habits from VS Code, such as F2, Del and Ctrl+P. Do not
  take its settings: each "option, off by default" in §2 is a decision it did not make.

**Recommendation:** the file browser as one change, then breakpoint conditions, Ctrl+P and Sticky Scroll, then Changes.

**The user's choices** (2026-12-29, of the ten comparisons):

| | Chosen | Built |
|---|---|---|
| The window, the marks in the tree, renaming a file | VS Code's. Renaming also offers to change the lines that name the file | Yes |
| Clicking through files | One tab that the next click reuses, until an edit or a double-click | Yes |
| Finding a file | The box above the tree, also on Ctrl+P | Yes |
| Commit, and the history of a file | VS Code's: Staged Changes and Changes, and Timeline | No |
| Breakpoints | "Stop only when", as a sentence under the line | No |
| The toolbar | It stays, and can be hidden | Yes |
| Tests | Both: VS Code's tree at the left, and the failures in our list at the bottom | No |
| Stopped at a breakpoint | Call Stack at the left, Variables and Watch at the right | Yes |
| Long SUBs | VS Code's Sticky Scroll | No |
| The program that Run starts | A ▷ in the column of M and U, with no words | Yes |

Of §2's rows marked Yes, three are not built: files from the Explorer of Windows, undo of a move or a delete, and
selecting several files.

Points 2 and 3 of §4 are therefore not taken.

What Sticky Scroll shows by default is what the outline lists, up to 5 lines. Our language server lists SUBs and FUNCTIONs,
not IF or FOR, so one line stays at the top.

**VS Code changes the lines that name a renamed file only where the language's extension does it.** For TypeScript it
asks each time, by default. For BASIC, `qb64rust lsp` answers `workspace/willRenameFiles`, so both our IDE and VS Code offer
it.

## 6. Sources

- VS Code: the pages "User interface", "Basic editing", "Code navigation", "Custom layout", "Debugging", "Testing",
  "Staging and committing" and "Source control history" of <https://github.com/microsoft/vscode-docs>. Its defaults are
  from `files.contribution.ts`, `workbench.contribution.ts` and `editorOptions.ts` of
  <https://github.com/microsoft/vscode>, branch `main`.
- IntelliJ IDEA: <https://www.jetbrains.com/help/idea/project-tool-window.html>,
  <https://www.jetbrains.com/help/idea/safe-delete.html> and
  <https://www.jetbrains.com/help/idea/commit-and-push-changes.html>. That it does not follow the file in front by
  default is from its guide for people coming from Eclipse, through a search's extract.
- Zed: <https://zed.dev/docs/project-panel>, and <https://zed.dev/docs/reference/all-settings> through a search's extract.
- Visual Studio: <https://learn.microsoft.com/en-us/visualstudio/ide/use-solution-explorer>, through a search's extract.
- 62 IDEs, one note each: `..\basic-renaissance\25-ide-survey\`.
