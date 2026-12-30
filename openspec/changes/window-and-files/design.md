# Design

See `proposal.md` for the reasons. The user's choices are in `docs\studies\03-other-ides-ui.md` §5. Everything below that is
not marked as the user's is Claude's. The IDE, the library (`gpui` 0.3.0, `gpui-base` and `gpui-component` 1.0.0),
`crates\lsp` of QB64Rust, and VS Code's defaults on its branch `main` were read on 2026-12-29.

## Context

- **The left panel has four tabs** (`LeftTab` in `src\app.rs`): Files, SUBs, Breakpoints, Call Stack. Find Results is a tab at
  the bottom.
- **A click in the tree goes the way of File, Open** (`go_to_file`): it always makes a tab, and moves the keys to the code.
- **Changing closed files is solved for Rename**: `read_closed`, `open_closed` and `make_changes` in `src\tools.rs`.
- **The server tells of errors in files that are not open**, for each open program. The IDE drops them (`show_diagnostics` in
  `src\app.rs`).
- **The server does not know the folder that the user works in.** The IDE names the whole drive as its workspace, so that a
  file may be opened from anywhere.
- **What belongs to a file is kept under its path**: breakpoints, the options of a run, and the history, whose folder is named
  by a hash of the path.

## Goals / Non-Goals

**Goals:** nobody loses text or a file through the tree; a rename does not break a program without a word; no new setting is
needed for any of it.

**Non-Goals:** an index of the files; a watcher of the disk; an undo for changes to files; Git commands that change anything.

## Decisions

### The window

**D1. The left panel shows one view, chosen by an icon** (user). `LeftTab` becomes Files, Search, and Debug. There is an icon
only for a view that exists, so Changes and Tests are not drawn yet. The panel loses its ✕, and a click on the marked icon
closes it, as in VS Code. Esc and the View menu work as before.

**D2. Find Results moves to the Search view.** The drawing has the Search icon but does not show its view, so this is
Claude's reading of "VS Code's window". A search and its results then stand together, and the bottom panel is left to what
comes from a build. *Alternative:* keep the list at the bottom, with the icon opening it there. Not taken: an icon at the left
that opens something at the bottom surprises. The cost is width: the panel is 280 pixels wide, so a result's row shows the
line number and the text, under a row with the file's name. *The rows' content stays that of the spec `find-in-files`.*

**D3. The Outline is today's SUBs list, moved.** It keeps its box and the SUBs of all files of the program. VS Code's Outline
lists only the file in front. Not taken: finding a SUB in any of 63 files is what the list was made for.

**D4. Call Stack and Breakpoints are the two parts of the debug view** (user, of the drawing "Stopped"). Variables and Watch
stay at the right. `before_stop` keeps the view that was shown, as it keeps the tab today.

**D5. The row of tabs is always drawn.** With the toolbar hidden, Run needs its place at the right of it, and a row that comes
and goes would move the code. The buttons are one function, drawn in the toolbar or in the row. The program's name and
command line, which the toolbar shows, are then in the tooltip of Run: the ▷ in the tree marks the program already.

**D6. The toolbar's state is a setting**, in `settings.json` and in the form, not in the session. The session of a second
window is not kept, and hiding the toolbar is meant for good.

**D7. The path above the code asks the server for the file's SUBs** (`textDocument/documentSymbol`), which gives each one's
range, when the server's errors arrive after a parse. Moving the cursor asks nothing. *Alternative:* a list of the files of
a folder on a click, as in VS Code. Not taken now: the tree beside it does that.

### The tree

**D8. A click looks, a double-click or Enter opens.** This is the reused tab the user chose, with VS Code's rule for the keys.
The keys must stay in the tree after a click, because F2 and Delete mean the file there and the code elsewhere. If a click
moved them, a person who clicks a file and presses F2 would rename a variable. *Cost:* who clicks a file and types gets
nothing. The question before a deletion covers the case of Delete.

**D9. The reused tab is a flag on the tab.** The next click in the tree replaces that tab at its place in the row. It clears on
the first change of the text, so a tab with unsaved changes is never replaced. VS Code's defaults are the same: a tab opened
from quick open or by going to a definition stays (`enablePreviewFromQuickOpen` and `enablePreviewFromCodeNavigation` are off
in `workbench.contribution.ts`).

**D10. The box walks the folder with Find in Files' walk**, so both leave out the same. The walk starts when the box gets the
keys and runs in the background; typing filters the list that is there. Each typed word must be in the path. *Alternative:*
VS Code's match of letters in order, where `rcap` finds `railroad_capacity`. Not taken: it lists what a beginner cannot
explain, and the SUBs' box works with parts of names already.

**D11. Errors are kept by path, not by tab.** `show_diagnostics` puts each file's count in one map, and the tab's own copy stays
for the editor. The tree, the status line and the marks of folders read the map. A file's entry goes when the server sends
an empty list, which it does for a file that is no longer in an open program; a task checks this.

**D12. Git is asked by running it:**
`git --no-optional-locks -c core.fsmonitor=false status --porcelain=v1 -z --branch --untracked-files=all --ignored=matching`.
One call gives the marks, the ignored names and the branch. In Civil War Strategy's folder it took 0.4 s on 2026-12-29. It
runs in the background at the moments when the tree is read again, never two at once, and the marks shown stay until the
answer comes. `--no-optional-locks` keeps it from writing to the repository, and `core.fsmonitor=false` keeps a repository's
own settings from starting a program. *Alternatives:* the crates `gix` or `git2`. Not taken: each is a large dependency for
one question, and the Changes view will need the Git program too, since it reads the user's settings and sign-in.

**D13. ▷ follows `program_to_run`** (user, for its place and that it has no words). It is the function that F5 asks, so the mark
cannot say something else than Run does.

### Changing files

**D14. The box for a name is a row of the tree.** A new file has a row of its own at the top of its folder until Enter. The rows
come from `items` in `src\files_panel.rs`, which gains this one. The tree is not built anew from disk while the box is open,
so that a refresh does not take the box away.

**D15. Every change to a file goes through one module without a window**, `src\file_changes.rs`: check the name, make, rename,
copy, and say what went where. The window then moves what belongs to each path: the tab and its document on the server,
breakpoints, run options, the history's folder, the list of recent files, the places of Go Back, and the open folders of the
tree. One function takes the old and the new path and does all of it, for a file or for each file in a folder. A rename
never replaces a file: Windows is asked with `MoveFileExW` without its flag to replace, since `std::fs::rename` sets it.

**D16. The Recycle Bin is Windows' own `SHFileOperationW`** with `FOF_ALLOWUNDO` and `FOF_WANTNUKEWARNING`. `windows-sys` is a
dependency already. With the second flag Windows itself warns before it deletes for good
(<https://learn.microsoft.com/en-us/windows/win32/api/shellapi/ns-shellapi-shfileopstructw>). The path must be whole, or it
does not go to the Recycle Bin (the same page). It stands behind the trait `Dialogs`, so a test never deletes through it.
*Alternative:* the crate `trash`. Not taken: a new dependency for one call. Another system than Windows refuses Delete and
says why, until the IDE is built for it.

**D17. No undo for changes to files.** VS Code has one (`explorer.enableUndo`). Here a rename is undone by a rename, which offers
the lines again; a deletion, from the Recycle Bin. Dragging asks first, as VS Code does (`explorer.confirmDragAndDrop`).

**D18. Cut and Copy stay inside the IDE.** Pasting files from the Explorer, or dragging them in, is left out. A later change can
add it, since the library hands over such paths.

### The lines that include a file

**D19. The language server finds them, through `workspace/willRenameFiles`** (user: renaming as in VS Code, with the offer). It
is the protocol's own request, so VS Code asks it with no code in our extension. The server answers with the edits
(<https://microsoft.github.io/language-server-protocol/specifications/lsp/3.17/specification/>, "WillRenameFiles Request").

**D20. The server reads each BASIC file by itself, and parses no program.** For each `$INCLUDE` in a comment it works out the
file that the name means from the folder of the including file, and compares that with the old places. This finds lines in
programs that are not open, and in a `$IF` branch that is off. An open document counts with its text. A name that is found
in the compiler's folder or in a dependency is left alone. *Alternative:* the parsed programs. Not taken: the server knows
only the open ones, and `tests\rules_test.bas` is usually closed.

**D21. The new name keeps the line's own style**: the slashes it was written with, and a path from the including file's folder. A
line that still finds its file is not touched, so a folder that is moved whole keeps the lines inside it. The moved file's
own lines get new paths.

**D22. The client says where to look.** The IDE adds a member `searchIn` with the folder of the Files view to the request. The
server passes over names that start with a dot, and stops at 2,000 BASIC files with a message, which the IDE shows. Without
the member it takes the workspace folder that holds the file, which is right for VS Code. *Alternative:* making the IDE's
workspace the folder shown. Not taken: that bound decides which program a file belongs to, and the drive was chosen for it.

**D23. The file is renamed first, then the question comes.** The IDE asks the server before the rename, as the protocol says,
and puts the edits in the new places. The question lists the lines, as in the drawing. If the server does not answer within
5 seconds, the rename goes on and the status line says that the lines were not looked for.

**D24. The changed lines are saved**, unlike those of Rename in the code. The file's new name is on disk already, so an unsaved
line would leave the program broken for any other program that builds it. A file with other unsaved changes is not saved,
because that would write what the user did not ask to write. All files are read and checked before one is written, as in
Replace. A file that was closed is written without a tab, and its history gets a version first.

**D25. Modules and `qb64rust.toml` are named, not mended.** `IMPORT Words` finds `words.bas` by its name, so a new file name
means a new module name and a change to every use of it. The server refuses that in Rename too. The server says so with
`window/showMessage`, which the IDE shows already. The same goes for `main` in `qb64rust.toml`. VS Code shows it as well.

## Risks / Trade-offs

- **The change is large**: about a dozen modules of the IDE and one of QB64Rust. → The groups of `tasks.md` leave a window that
  works after each, so a fault can be traced. It is one handover, since half of the new layout is worse than either.
- **Many window tests name today's tabs.** → They change with group 2. A test keeps what it checks and gets the new place.
- **`git status` can run a filter program that a repository's own settings name.** Opening a downloaded folder with a prepared
  `.git` could so start a program. → Git refuses a repository that belongs to another user, but not this case. VS Code
  asks whether a folder is trusted. Not solved here: it is a question for the change that builds Changes, and `README.md`
  says it.
- **A folder with very many untracked files** makes `git status` slow. → It never holds up the window, and the tree is shown
  without the marks until it ends.
- **Moving the history's folder can fail** after the file was renamed. → The rename stands, and the status line says that the
  versions stayed under the old name.
- **A path longer than Windows' old limit** cannot go to the Recycle Bin through this call. → It fails with a reason, and the
  file stays.

## Migration Plan

`session.json` gains the reused tab and whether the Outline is open. The view at the left is not kept: a start always shows
Files. `settings.json` gains two keys, and a file without them reads as today's behavior: the toolbar shown, and asking
about the lines.

The server's request is built first, in QB64Rust. The IDE looks for it in the server's answer to `initialize`, so either can be
released before the other.
