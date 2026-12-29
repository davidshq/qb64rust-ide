# Design

See `proposal.md` for the reasons. The library was read in its source (`gpui` 0.3.0, `gpui-base` and `gpui-component`
1.0.0, `ignore` 0.4.35), and the folders were counted, on 2026-12-28.

## Context

- **Every opened file is BASIC today.** `make_tab` gives each editor BASIC's colors and opens each file on the language
  server. File, Open has allowed any file all along; a Files panel makes it an everyday case.
- **Find Results holds one list**, the uses of a name (`Uses` in `src\tools.rs`).
- **Changing files that are not open is solved.** Rename opens them behind the file in front and changes each in one
  step of Undo (`make_changes`; design D3 to D5 of `code-tools`).
- **The server names a file's program, not a program's files** (`qb64rust/program`).
- **A project's folder holds far more than its files.** Civil War Strategy has 303 files in Git, 63 of them BASIC. On disk
  its folder has about 32,600 files, 322 of them BASIC, because test runs leave copies there. Walking it took 0.5 s,
  with the disk's cache warm.
- **The library has a tree** with arrow keys, a menu for each row, and folders whose contents are loaded when they are
  opened.

## Goals / Non-Goals

**Goals:** nothing to set up before the panel or the search is of use; no folder is read whole for the panel; no result
is left out without a word.

**Non-Goals:** a project file of the IDE's own; an index of the files; a watcher of the disk.

## Decisions

**D1. The folder follows the program, and Open Folder pins one.** The folder is worked out in one place, for the panel
and the search alike. It changes only when the main file of the program in front is outside it, so going between a
program and its files does not move the tree. The main file decides, not the file in front, because the server names a
file's program only after the file is open: until then the folder of `commands\army.bm` is `commands`, and the file is
inside that one too. *Alternatives:* only a folder the user opens, as VS Code does. Not taken: someone who opened
one program would see an empty panel and have to answer a question first (study 01 §4, rule 3). The nearest folder
above with `qb64rust.toml` or `.git`: not taken, since a program needs neither.

**D2. The panel comes when it is asked for**, by Ctrl+Shift+E, the View menu or Open Folder. Opening a file never opens it.
Study 01 §4 rule 1 says that the panel "comes with a folder", and Open Folder is that.

**D3. The panel only shows and opens.** *Alternative:* New, Rename and Delete too. Not taken now: a renamed include file
breaks the `$INCLUDE` lines that name it, and a deleted one should go to the Recycle Bin and close its tab. Each wants
rules of its own. New and Save As make a file, and Show in Explorer leads to the rest.

**D4. The tree reads a folder when it is opened**, in the background, one level at a time. It reads the open folders again
when the window comes to the front (where changed files are noticed already), after a save and after a build.
*Alternative:* a watcher of the disk. Not taken: a program's own folder is written to all the time by its test runs, and
the moments above cover what the user does.

**D5. The search is a function without a window**, `src\search.rs`: a folder, the open texts, the text to find and the two
choices go in; matches come out. It runs on a background thread, checks a stop flag for each file, and reports its count.
Columns are kept in UTF-16 units, as the language server's are, so that the existing code goes to a result. The crate
`regex` finds the text, which is escaped: it knows the letters' cases beyond ASCII, and gives places in the text as it
is, where a text put in lower case first can have other lengths.

**D6. `.gitignore` counts, and nothing has to be set.** Without it, a search in Civil War Strategy would list the copies
of its test runs beside the program: 322 BASIC files instead of 63. VS Code does the same by default, also in a folder
that is not a Git repository (<https://code.visualstudio.com/updates/v1_80>). The crate `ignore` reads the files. It is
told: no Git repository needed; no `.gitignore` above the panel's folder, so that a folder the user opens is always
searched even when a parent ignores it; not the user's global Git settings, and no `.ignore` files. Find in This Folder
walks from the panel's folder too and goes only into the chosen one, so that the program's own `.gitignore` counts: that
of Civil War Strategy names `tests/out/`, which holds 259 copies of BASIC files. *Alternative:* a
fixed list of names such as `build`. Not taken: it is wrong for a program whose own code is in `build`. The panel lists
ignored files as any others, since a person looks for a saved game or an executable there.

**D7. All text files are searched, not only BASIC.** A program's data and its `README.md` name the same things. A zero byte
in the first 8,000 bytes marks a file that is not text, for the search and for opening. A program saved in QuickBASIC
4.5's binary form should be such a file; task 1.1 checks it on a real one. Converting it is step 6 of study 01.

**D8. Enter starts the search, not each key.** A list that changes while one types is of no use before the word is whole,
and Replace needs a list that stands still.

**D9. Find Results stays one tab with one list.** The search box is always at its top. A search and Find All Uses replace
each other's list, and the one asked for last counts, however late the other's answer comes. `Uses` becomes a list that
may have a search behind it, and only then offers Replace: for a name, Rename is the right tool.

**D10. Replace goes the way of Rename.** It reads the files that are not open, searches each file again in the text of its
tab or the one it will open with, and compares with what was listed. Only when all agree does it open the closed ones and
make the changes, so a refusal leaves no new tabs behind. So a file changed on disk,
or one that opens in another encoding than it was searched in, stops the replacement and is not damaged by it. The
button names its count, and that is the question before the act; there is no further one. The limit of 50 files keeps
one click from opening hundreds of tabs. Afterwards the list is emptied; the changed tabs show the result. The part of
`rename` that opens closed files becomes a function of its own for both.

**D11. The kind of a file follows from its name**, `.bas`, `.bi`, `.bm` and `.inc` being BASIC. A plain text tab has no
document on the server and no BASIC highlighter. A tab without a document exists already, when the server is not there,
but the commands then say that the server is missing. So the commands for BASIC ask one function first, which says that
the file is not BASIC. Convert skips the line that declares the encoding. When Save As changes the kind, the tab gets a
new editor with the same text, cursor and scroll position, instead of a live editor being switched; Undo starts anew.
*Alternative:* a list of endings that are not BASIC. Not taken: a program's data files have any ending. TOML and Markdown
get no colors of their own in this change.

**D12. A file over 50 MB does not open.** Opening reads the whole file while the window waits, and a Files panel puts a
large log one click away. The size is asked before the file is read. The limit is well above any BASIC source and was
not measured.

**D13. The keys are VS Code's**: Ctrl+Shift+F and Ctrl+Shift+E
(<https://code.visualstudio.com/docs/reference/default-keybindings>), by the user's ruling of 2026-12-21 that the default
keys are today's common ones. Neither is taken on Windows. On macOS they are Cmd+Shift+F and Cmd+Shift+E.

**D14. A program never saved is only in its tab.** It is searched under the name of its tab. Its file in the temporary
folder is the IDE's own: once the tab is closed, a click on its line and Replace say so and do not open that file. The
empty program that the IDE starts with is not searched when there is a folder, since it gives way to the first file
opened and nobody wrote it.

## Risks / Trade-offs

- **An include file with another ending**, such as `lib.txt`, opens as plain text, where today it has colors. → Its
  program still builds, and Rename still changes it. If someone has such files, the server can be asked.
- **A program in Documents or Downloads** makes that whole folder the one searched. → The search says after a second how
  far it is, and has Stop. The panel reads only what is opened.
- **A BASIC file declared code page 437 whose bytes are also valid UTF-8** is searched as UTF-8. → Only letters above 127
  can be missed or shown wrong, and Replace refuses rather than damages (D10).
- **Results grow old** when a file is edited after the search. → A click then goes to the line number listed. Find All Uses
  has the same limit. Replace checks.

## Migration Plan

`session.json` gains the opened folder. A session without it reads as none opened. The change `debugger` is archived
before this one, because the text of "Three panels with one job each" here builds on its text.
