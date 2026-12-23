# Design

The library's behavior below was read from its source on 2026-12-23 (`gpui` 0.3.0, `gpui-base` and
`gpui-component` 1.0.0), and QB64Rust's from its checkout. What was measured says so.

## Context

- **One of everything.** `Ide` in `src\app.rs` holds one `EditorState`, one `Document`, one `path` and one `named`.
  `load` and `new_program` replace the text with `set_value`, which clears the undo history.
- **The server takes many documents.** `qb64rust lsp` keeps a map of open documents and publishes diagnostics by
  address. It also sends `qb64rust/program`, which names the main file of each open document's program and how it was
  found (`settings`, `open`, `disk`, `none`). The IDE ignores that notification today.
- **A definition in another file goes to the wrong place today.** Without a `show_document` handler the editor moves
  the cursor in the open file to the other file's line numbers.
- **Encodings.** `load` reads every file as UTF-8 with replacement characters. The IDE never sends
  `qb64rust/documentEncoding`, so the server takes every document as code page 437.
- **Line endings.** The editor inserts `\n` on Enter and keeps the `\r` it is given. So a line added to a Windows
  file makes it mixed.
- **The first window.** `Bounds::centered` already limits the size to the screen's free area. But that size is the
  inside of the window, and the Windows platform code (`calculate_window_rect`) adds the title bar and the borders
  around it. On a small screen the window is therefore taller than the free area by the height of its frame.

## Goals / Non-Goals

**Goals:** text typed is never lost, by a close, a crash, a save in the wrong encoding or another program's write;
and the parts that decide this are plain functions with unit tests, apart from the window.

**Non-Goals:**

- Watching files while the IDE is in front. The check runs when the window becomes active and before each write.
- Merging two versions of a file. The user compares and chooses.
- Choosing a program's main file by hand (step 4, "choose the program").
- Encodings other than code page 437 and UTF-8.

## Decisions

**D1. A tab owns its editor.** `Ide` holds `tabs: Vec<Tab>` and the index of the one in front. A `Tab` has its own
`EditorState`, so cursor, scroll and undo need no saving on a switch. It also has its `Document`, path, encoding,
line ending, the text last saved, and the file's stamp on disk (D6). All tabs share one `LspClient`; `Document`
already keeps its own address and version. Diagnostics go to the tab with their address.
*Alternative:* one editor whose text is swapped. Not taken: `set_value` clears the undo history.

**D2. The server says which program Run builds.** The IDE keeps the last `qb64rust/program` of each tab. Run builds
its `program`, or the file itself when that is null and the file is a `.bas`. The changed files to save first are the
tabs with the same program. The IDE does not search for `$INCLUDE` lines itself (study §4, rule 8). With no server
there is no compiler either, so nothing is built.

The server looks for a program that is not open only within its workspace folders. Its answers for an include file
whose program is not open, asked of the built `qb64rust lsp` on 2026-12-23:

| The include file | `source` | `program` |
|---|---|---|
| Beside its program, in the server's start folder | `disk` | found |
| Beside its program, in another folder | `disk` | found |
| In a folder below its program's, with only a start folder given | `none` | null |
| The same, with the drive's root as a workspace folder | `disk` | found |

So the IDE gives the server the root of the start folder's drive and of the Documents folder's as
`workspaceFolders`. With its program open, the include file is found wherever it is. The server writes a drive as
`file:///c%3A/`, so addresses are compared as paths.

**D3. The IDE's data is in `%LOCALAPPDATA%\qb64rust-ide`** (`dirs::data_local_dir`), beside no other program's:

```
settings.json
recent.json
sessions\1\lock  session.json  unsaved\<n>.bas
sessions\2\...
history\<key>\file.json  <time>.<encoding>.gz ...
```

`Setup` holds the folder, so a test gives its own, and the variable `QB64RUST_IDE_DATA` names another for a trial of
the real IDE. It is local, not roaming, since it holds paths of this computer.
It is outside the install folder, so an uninstall and an update leave it. *Alternative:* unsaved text beside the
user's file. Not taken: it puts files in the user's folders that they did not make.

**D4. Unsaved text is written as it is typed.** A change starts a timer of one second, started again by the next
change, but never past five seconds from the first. Then the text of each changed tab goes to `unsaved\` and
`session.json` is written. Closing the window writes at once (`on_window_should_close`, and Exit takes the same path).
Each file is written under another name and renamed over the old one, so a crash leaves the old or the new one whole.
Unsaved text is kept as UTF-8 whatever the file's encoding, so a character that cannot be saved is still kept. Each
unsaved text has a small `.json` beside it with its file's path and encoding, so that a damaged `session.json` loses
no text.

**D5. Each running IDE has a session of its own.** It takes the lowest folder in `sessions\` whose `lock` file it can
lock (`std::fs::File::try_lock`), and holds the lock until it ends. The system frees the lock after a crash. At the
start it also takes in the unsaved text of other folders that nobody holds, then empties them. A file has one tab:
one with no unsaved text takes the other IDE's, and of two texts that differ the second becomes an "Untitled" program.
It is not put in the history, which can be turned off.
*Alternative:* one IDE at a time, a second start bringing the first to the front. Not taken: two screens with two
programs is a fair wish, and study §5a wants a second window later.

**D6. A stamp notices another program's change.** Each tab keeps the file's time and size at its last read or write.
They are compared when the window becomes active (`observe_window_activation`) and before each write. When they
differ, the bytes are read: equal bytes only renew the stamp. Different bytes load the file, or, with unsaved changes,
show a bar above the code with "Keep mine", "Load the file" and "Compare". Loading uses `replace_all`, which Undo
takes back. *Alternative:* the crate `notify`. Not taken: it reports while the user works elsewhere, when nothing
needs doing yet.

**D7. The history holds whole files.** `<key>` is the file's name and the start of a SHA-256 of its full path in
lower case. A version is the bytes as saved, compressed with `flate2`; its file's name holds its time and encoding, so
there is no index that could be lost or disagree. `file.json` names the file for a person who looks. The difference between two texts is made as a
unified patch by `similar`, read by `DiffFile::parse` and drawn by gpui-component's `Diff`.
*Alternatives:* storing differences only, which saves disk and makes a damaged file cost every later version; a
hidden Git repository, which needs Git installed.

**D7a. Four settings say what the history keeps** (the user asked for few, by days, versions and size, on 2026-12-23):

| Key in `settings.json`, under `history` | Default | |
|---|---|---|
| `every_version_days` | 30 | Every version of these days is kept |
| `days` | 365 | After them, the last version of each day, up to this many days in all. A smaller number than the one above counts as that one. 0 in both: off |
| `versions` | none | The most versions of a file |
| `megabytes` | 250 | The most space for the versions of a file, compressed |

A day counts only when the file was saved on it, as IntelliJ IDEA counts its "working days"
(<https://www.jetbrains.com/help/idea/local-history.html>), so an old project keeps its history. Which versions stay
is a function of their times, sizes and these four numbers, so its test needs no clock. It runs for a file when a
version is added to it.

The space was estimated from the games' sources, compressed with `gzip` on 2026-12-23. The largest, `rules_test.bas`
of Civil War Strategy, is 232 KB and 52 KB compressed; `CIVWAR2B.BM` is 71 KB and 19 KB. Saved 100 times on every
day, they need about 175 MB and 65 MB for a full year of days. So the limit of 250 MB should not be met in ordinary
use. *Instead of* one version an hour after the first day, which the user found too aggressive.

**D8. The server says how a file is declared.** What declares an encoding is five steps in QB64Rust (spec
`compiler/source-encoding`), and the IDE must not copy them (rule 8). QB64Rust gets a request
`qb64rust/declaredEncoding` with `{ uri }`, answered with `{ encoding, by }`: `cp437` or `utf8`, and `line`,
`settings` (the settings file or the program's UTF-8 strings) or null. It works for a file that is not open, read
from disk, and for one that is not there yet, which Save As of a new program needs.

When a file is opened, the IDE reads its bytes and asks. The choice then is a plain function of the bytes and the
answer, as the spec `file-encoding` says. A null `by`, an older compiler that does not know the request, no server,
or no answer within half a second counts as nothing declared.

*Why a file that declares nothing may open as UTF-8, though QB64Rust reads it as code page 437:* it shows what other
editors show, and the server then gives its warning `undeclared-utf8`. A code page 437 file that is valid UTF-8 by
chance, such as one whose only such bytes are `┌┐`, looks wrong until the user reads it as code page 437. Its bytes
are kept either way.

**D8a. A new program is UTF-8, and says so once it matters** (user, 2026-12-23: "new (next) apps should use UTF-8 by
default, unless intentionally disabled"). A tab made by Ctrl+N or at the first start is marked as new, and the
session keeps the mark. While its text is ASCII, both encodings give the same bytes and nothing is added. At the
first character above 127 with nothing declared, the IDE inserts `$STRINGS:UTF8`, which makes the file and its strings
UTF-8, as the edition `next` does. That line is legal only in a main file, so an include file (`.bi`, `.bm`) gets
`'$ENCODING:UTF8`. The insertion is an undo step of its own.

A single file cannot choose the edition `next` today: only `qb64rust.toml` and `--edition next` can. The IDE does not
write a `qb64rust.toml` beside a saved program, since it would change every other program in that folder. When QB64Rust
has a line `$EDITION:NEXT`, a new program starts with it, and this insertion goes.

**D9. One table of 128 characters is in the IDE.** Decoding needs code page 437's upper half, and `encoding_rs` does
not have it. The bytes below 128 stay as they are, control characters included, as the server's own table has them.
A test compares the table with the recorded output of `qb64rust convert --to utf8` for the 128 bytes.
*Alternative:* running `qb64rust convert` on a copy at each open. Not taken: a process for each file, and none
without a compiler.

**D10. The editor's text has `\n` only.** Reading takes the `\r` of each `\r\n` out and notes the commoner ending;
writing puts it back. A `\r` alone stays in the text. So the only files whose bytes change unasked are mixed ones,
and only when they are saved.

**D11. The user's file is written in place**, not replaced by a rename, so that its permissions and links stay. The
unsaved copy is removed only after the write succeeded, so a write that fails halfway loses nothing.

**D12. Back and forward are one list of places** (tab or path, line, column) with a position in it. Every jump goes
through one function that records where the cursor was and where it goes. Typing and scrolling record nothing.

**D13. The right panel gets tabs**, Help and History, built as the bottom panel's are. Compare in D6 opens History
with the file on disk chosen.

**D14. The first window leaves room for its frame.** The size inside is the smaller of 1100 by 720 and the free area
less an allowance for the frame. It is a plain function of the free area. The allowance is 24 by 48 pixels; the
frame measured 16 by 39 on Windows 11 at a scale of 100% (2026-12-23). A session's earlier place is used only when it lies on a connected screen, and is limited in the
same way.

**D14a. Closing a tab asks, closing the IDE does not** (user, 2026-12-23: "we should ask or save"). A closed IDE brings
the text back at the next start by itself; a closed tab would not. It asks rather than saves, because a save would
write half-done edits into the user's file. The question is one more method of `Dialogs`, so that a test answers it.

**D15. Modules.** `src\files.rs` (bytes to text and back, stamps, writing), `src\session.rs`, `src\history.rs` and
`src\places.rs` know nothing of the window. `src\place.rs` holds the window's place. `src\tabs.rs` (the open files)
and `src\saving.rs` (saving, changes on disk, encodings, the history's list, keeping the session) are parts of
`Ide`, whose file would be too long with them.

**The keys** Ctrl+Tab, Ctrl+W, Ctrl+Shift+T, Ctrl+G, Alt+Left and Alt+Right are Claude's choice, as today's common
ones; other editors' documentation was not checked. The editor binds none of them on Windows. On macOS it binds
Alt+Left and Alt+Right to moving by a word, so those two need others there when macOS comes (step 8).

**D16. The keys follow the command.** The menu bar gives the keys back to where they were when it closes, which is
after the command has run. A tab chosen in a menu would leave them in the hidden editor, where no key and no command
arrives. So a command that moves the keys says where to, and the next frame puts them there again.

## Checked in the real window

On 2026-12-23, on Windows 11, a debug build of the IDE was driven through gpui-kit's driver, with a `qb64rust` that
has the request of D8 (task 8.2):

| What | Result |
|---|---|
| Run with `turn.bm` in front and `game.bas` not open | The toolbar said "runs game.bas", and the program that ran had the include files' code |
| Go to Definition of `Supply`, from the editor's own menu | `armies.bm` came to the front, and Alt+Left went back to `turn.bm` |
| An error after `é` in a UTF-8 file, beside the same line with `e` | The underline is at the same place |
| `PRINT "é"` typed into a new program, then F5 | `$STRINGS:UTF8` was added, and the program's window showed `é` |
| The process ended two seconds after typing | The next start showed the text, and the file on disk was as before |
| A second IDE beside the first, both closed with unsaved text | The second started without the first one's file. The next start had both texts |
| Another program's change to a file with unsaved changes | The bar with its three choices, Compare in the History tab, and Keep mine |
| Closing a tab with unsaved changes | Windows' own message box with Save, Don't Save and Cancel. Its close button left the tab open |
| The start with 20 files of 2,000 lines | 0.7 s to the first command answered, against 0.4 to 0.5 s with one file, in three starts each |

Not reached: Open and Save As through the system's file dialogs, which the driver cannot fill in; a small screen,
which is for the installer's next run in Windows Sandbox; a second screen; and Windows' own message that the window
became active, which the driver's window does not get by itself and the script sent.

## Risks / Trade-offs

- [A fault in keeping unsaved text loses work, and nobody is asked any more] → the write and read are unit-tested,
  damaged files included, and task 8.2 kills the real IDE while text is unsaved.
- [Unsaved text and old versions stay on the computer, where a user may not expect them] → the README and the
  installer's README name the folder.
- [The tab change touches most of `app.rs`] → it is a step of its own with one tab and no new behavior first, checked
  by today's window tests.
- [Many editors and documents open at once cost memory and server time] → a restored tab makes its editor at the
  start, and 20 files cost about 0.3 s ("Checked in the real window").
- [The server looks for a program within its workspace folders] → an include file on a drive that is neither the
  start folder's nor Documents' is found only beside its program, or with its program open (D2).
- [The request of D8 is in no release yet] → without it a declared ASCII file is taken as code page 437, and the first
  character above 127 typed in it is written so. Step 2's installer needs a newer QB64Rust release in any case.
- [A new program saved with only ASCII and opened another day looks like an old one, so an `é` typed then is saved in
  code page 437] → it prints correctly either way; `$EDITION:NEXT` ends the difference.
- [Settings in a file are hard to find until there is a form] → the README names the file and its four keys.
- [A clock set back orders versions wrongly] → the list is by time; accepted.

## Migration Plan

There is no released IDE and no earlier data. The folder's files carry a version number, so that a later format can
read this one.
