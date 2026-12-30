# qb64rust-ide

An IDE for [QB64Rust](https://github.com/davidshq/QB64Rust), for anyone who writes BASIC: one window with a
menu bar, an editor, a Run button, help beside the code and the errors in one place. It is native Rust, drawn by
[gpui](https://github.com/zed-industries/gpui) with the code editor of
[gpui-kit](https://github.com/longbridge/gpui-component).

It began as the prototype that QB64Rust's study 72 ("An IDE of our own", in its `docs/studies/archive/`)
recommends, and it answered that study's questions. Who the IDE is for, what it looks
like, its whole feature list and the order it is built in: `docs/studies/01-the-ide.md`, with mockups in
`docs/studies/01-mockups/index.html`. Its decisions: `docs/DECISIONS.md`.

## What it does

- **Edit** programs, with line numbers, folding, and colors for each kind of word. The colors come from QB64Rust's
  language server and need `qb64rust` 0.11.0 or later; without it the code is plain. Each open
  file has a tab. The path above the code names its folders and the SUB the cursor is in. Ctrl+Tab and
  Ctrl+Shift+Tab go through the tabs, Ctrl+W
  closes one, and Ctrl+Shift+T opens the last closed one again.
- **Nothing typed is lost.** Closing the IDE asks nothing: the next start brings back the open files, their
  cursors and every unsaved change, programs never saved among them. Unsaved text is written a second after
  the last key, and at the latest five seconds after the first, so a crash loses a few seconds at most. Closing
  one tab with unsaved changes asks whether to save them.
- **A history of each file** (File, History of This File), in the panel on the right, with no Git: every version
  the IDE saved, what differs from the text in the editor, and Restore. "Settings and data" below says how much
  is kept.
- **Changes by another program** are noticed when the window becomes active and before a save. An unchanged
  file is loaded again. For one changed on both sides the IDE asks which text to keep, and the other goes into
  the history.
- **Code page 437 and UTF-8.** An old program shows its boxes and accents, and is saved with its own bytes and
  line endings. The status line names the encoding, and File, Encoding reads the file in the other one or
  converts it. A new program is UTF-8: at its first character above 127 the IDE adds `$STRINGS:UTF8`, or
  `'$ENCODING:UTF8` in a `.bi` or `.bm` file.
- **Errors as you type**, underlined, from QB64Rust's own language server (`qb64rust lsp`). The status line at
  the bottom says "OK" or shows the first error. It also counts the errors and warnings of all files of the open programs,
  and a click on the numbers goes to the first error.
- **Completion, hover and go to definition**, from the same server. A definition in another file opens it.
- **The parameter hint**: the form of the SUB, FUNCTION or statement being typed, above its line, with the current
  argument in bold. Ctrl+Shift+Space shows it at any time, and Esc closes it.
- **Rename** (F2) changes a name in every file of the program. It opens the files it changes and saves none, and one
  Undo in each takes it back. **Quick Fix** (Ctrl+.) offers what the server can change at the cursor, such as adding a
  missing `$EXTENSIONS` line. **Format This File** (Shift+Alt+F) lays the file out as `qb64rust.toml` says.
- **Help while typing.** Ctrl+/ comments the selected lines out and in again. Enter after the first line of a block,
  such as `FOR` or `SUB`, adds its closing line if it is missing. Typing `sub`, `function`, `select`, `type`, `for`,
  `do`, `dowhile`, `if` or `ifelse` alone in a line and choosing the entry with a description puts in the whole block;
  Tab goes through its places. The closing line and these blocks need a `qb64rust` newer than 0.9.0. A setting tidies
  each line as the cursor leaves it ("Settings and data" below).
- **Expand Selection** (Shift+Alt+Right) selects the word, the expression, the statement and the block around the
  cursor, one step at each press. **Shrink Selection** (Shift+Alt+Left) takes a step back. They need `qb64rust`
  0.11.0 or later.
- **The Files view** (Ctrl+Shift+E) shows the folder of the program in front as a tree. It is open at the start, unless you
  closed it. File, Open Folder shows another folder until Close Folder.
  - A click shows a file in a tab that the next click uses again; its name is slanted. A double-click or a change to the text
    makes the tab stay.
  - The box above the tree (Ctrl+P) finds a file by parts of its name and its folders.
  - A red name and a number are errors. M is a file changed since the last Git commit, U one that Git does not know, and gray
    one that `.gitignore` names. A folder shows a dot for what is inside it. ▷ is the program that Run starts.
- **Changing files in the tree**: New File, New Folder, Rename (F2), Cut, Copy, Paste and Delete, in the menu of a right-click
  and on their usual keys. Dragging moves a file, after a question. Delete puts it in the Recycle Bin. Open tabs, unsaved
  changes, breakpoints and the history go along with a renamed file.
- **After a rename or a move the IDE offers to change the `$INCLUDE` lines** that name the file, in every program of the
  folder. This needs a `qb64rust` newer than 0.11.0. An `IMPORT` of a renamed module is not changed; the status line says so.
- **Find in Files** (Ctrl+Shift+F) looks for a text in that folder and in the open files, with their unsaved changes.
  Match Case and Whole Word narrow it. A click on a line of the results goes there. A right-click on a folder in
  the tree searches that folder alone. Left out are hidden files, files that are not text or are over 4 MB, and what
  a `.gitignore` names.
- **Replace** in the same view changes every match in the list, or none when a file is not as it was searched. The changed
  files stay open and unsaved, and one Undo in each takes it back.
- **Files that are not BASIC**, such as `qb64rust.toml` or a `README.md`, open as plain text.
- **Moving around**, in the Search menu: Find, Replace, Find All Uses (Shift+F12), Go to Line (Ctrl+G), and Go Back
  and Go Forward (Alt+Left and Alt+Right) through the places jumped from. The Outline (Ctrl+Shift+O), below the tree of
  files, lists every SUB and FUNCTION of the open programs, with a box to find one by typing.
- **A menu bar** with every command and its key: File, Edit, Search, View, Run, Debug and Help.
- **Run** (F5 or the button): saves the program's changed files, builds it with `qb64rust`, and starts
  it with the debugger. Ctrl+F5 starts it without. A program that nothing stops looks the same either way. With an
  include file in front it builds the program that includes it, which the toolbar names. A build that reports errors or
  warnings opens the Problems tab at the bottom; a click on one goes to its file and line. The Output tab (View, Output)
  holds everything the last build printed.
- **The debugger.** The program stops at a breakpoint (F9 or a click beside the line number), where a runtime error
  happens, with Pause, or at its first line when F10 or F11 starts it.
  - From a stop: F5 goes on, F10 steps over, F11 steps into a SUB, Shift+F11 steps out of it, Ctrl+F10 runs to the cursor,
    and Shift+F5 ends the program.
  - Run and Debug (Ctrl+Shift+D), on the left, holds the call stack and the breakpoints. The call stack
    lists the SUBs that called each other. A click on one shows its line and its variables.
  - Variables, on the right, shows what each variable holds, with what changed since the last stop in color. Arrays and
    TYPEs open. A double-click changes a number or a string. Watch keeps the names you choose, for each program. The mouse
    on a name in the code shows its value.
  - Breakpoints stay with their lines while you type, and come back after a restart.
  - A program with `ON ERROR` stops at each error, also at those it handles. Continue goes on into the handler. Stop Where
    an Error Happens, in the Debug menu, turns these stops off for that program.
  - A stopped program does not draw its window. If another window covers it, what it showed comes back when it goes on.
- **A console program runs in the Output tab.** Its text appears there and stays after it ends, and a box under it
  takes what the program asks for. Run, Console in Its Own Window gives it a window instead, as a program needs that
  uses colors, `LOCATE` or `INKEY$`. Stop (Shift+F5) ends a program that hangs.
- **Build Only** (Ctrl+Shift+B) makes the program and does not start it. Use it for a program you give to others: F5
  leaves a larger one, built for the debugger. **Check Without Building** (Ctrl+F7) lists the errors and the warnings about
  likely mistakes, and leaves no file behind.
- **Command Line** (Run menu) sets what the program finds in `COMMAND$`. The IDE keeps it for each program, and the
  toolbar shows it.
- **Scratch Program** (File menu): one program that needs no name and no saving, to try something out. It is there
  again at the next start, and Save As makes it a file of its own.
- **Help** (F1 or the button): the language reference's page of the word under the cursor, in the panel on the
  right. The Help menu also opens the contents, every word from A to Z, the tutorial, the cookbook and the topic
  guides. The search box looks through every page as you type, and ◂ and ▸ go back and forward. Hover and
  completion say whether a word comes from QuickBASIC 4.5, QB64pe or QB64Rust (with `qb64rust` 0.11.0
  or later).
- **About the IDE itself**, in the Help menu. About gives its version, and the compiler in use with its version. **Check
  the Installation** looks at the compiler, the C++ toolchain, the language server, the debugger and the help, and builds a
  small program; for each that fails it says what to do. **Check for a New Version** asks GitHub for the latest release, when it
  is chosen and at no other time.
- **Examples can be used**: under each example of a help page are Run this example, Open as a new program, and Put
  it in my program.
- **Colors and text size**: as Windows, light, dark or classic blue. Ctrl+= and Ctrl+- make the text larger and
  smaller. Both are in **Settings** (File menu, Ctrl+,), with everything else that can be set.
- **Panels**: the icons at the left edge choose Files, Search, or Run and Debug, and a second click on one closes it. Help,
  History and Settings are on the right, Problems and Output at the bottom. The debugger adds Variables and Watch from a
  program's first stop to its end. Each opens when it has something to show or is chosen in a menu, closes with Esc, and
  keeps the size it was given, also after a restart. The window opens where it was, and always fits its screen.
- **The toolbar can be hidden** (View, Toolbar). Run and the debugger's buttons then stand at the right of the tabs.
- **Files named on the command line** are opened beside those of the last session. When an IDE runs already, it opens
  them and comes to the front.
- **New** (Ctrl+N), **Open** (Ctrl+O), **Open Recent**, **Save** (Ctrl+S), **Save As**, **Save All** and
  **Exit**, in the File menu. A new program can be run before it is saved: it lives in a file of its own in the
  temporary folder until then.

## Installing it

For Windows 11 on a 64-bit Intel or AMD processor. Download `qb64rust-ide-<version>-setup.exe` from the
[newest release](https://github.com/davidshq/qb64rust-ide/releases/latest) and start it. It installs for you alone,
asks for no administrator, and brings the compiler and its C++ toolchain, so nothing else is needed.

**The installer is not signed**, so Windows may stop it with "Windows protected your PC". More info and then Run
anyway start it. Smart App Control, which some Windows 11 machines have turned on, may block it with no way past.

Before that you can check that the file is the one that was released. In PowerShell:

```
Get-FileHash qb64rust-ide-<version>-setup.exe
```

The hash must be the one in the file `qb64rust-ide-<version>-setup.exe.sha256` of the same release. Capital and small
letters count as the same.

Close the IDE before you uninstall it. An open one goes on running, and two of its files stay in its folder.

## Running it from source

It needs a built `qb64rust` and, for help, QB64Rust's reference and guide. It looks for them in this order:

1. The compiler named by the variable `QB64RUST`, else `qb64rust\qb64rust.exe` in the IDE's own folder (where
   an install puts it), else the first `qb64rust` on `PATH`, else `..\QB64Rust\target\release\qb64rust.exe`, a
   checkout of QB64Rust beside this repository.
2. The reference's pages in the folder named by `QB64RUST_REFERENCE`, else `reference\entries` in the IDE's own
   folder, else `..\QB64Rust\docs\reference\entries`. The rest of the reference is
   taken from the folder above them, and the guide from the folder `guide` beside that one.
3. A `toolchain` folder in the IDE's own folder, if there is one and `QB64RUST_TOOLCHAIN_ROOT` is not set, is given
   to the IDE's own compiler as that variable. Any other compiler, and the IDE's own without that folder, finds its
   own toolchain.

Then:

```
cargo run --release
```

`qb64rust-ide --check report.txt` opens no window. It writes what Check the Installation shows into that file, and ends
with exit code 0 when every part works, else 1.

The first build compiles gpui and takes several minutes. It needs Rust 1.100 or later, which
`rust-toolchain.toml` pins.

## Settings and data

The IDE keeps its own data in `%LOCALAPPDATA%\qb64rust-ide`: the open files and unsaved text (`sessions\`), the
recent files (`recent.json`), the versions of the history (`history\`), the scratch program (`scratch\scratch.bas`),
each program's command line, console choice and watched names (`programs.json`), and the breakpoints
(`breakpoints.json`). `open\` is where one IDE leaves the names of files
for another that runs. They stay on this computer. An
uninstall leaves the folder, so that no work is lost; delete it to remove them. The variable `QB64RUST_IDE_DATA`
names another folder, for a trial.

Settings in the File menu (Ctrl+,) shows every setting, and a change there holds at once. They are in the file
`settings.json` in that folder, which can also be written by hand. These are the defaults:

```json
{
  "look": { "colors": "system", "text_size": 13, "toolbar": true },
  "history": { "every_version_days": 30, "days": 365, "versions": null, "megabytes": 250 },
  "typing": { "tidy_lines": false },
  "files": { "include_lines": "ask" }
}
```

| Key | What it says |
|---|---|
| `colors` | `system` (light or dark, as Windows is), `light`, `dark` or `blue` |
| `text_size` | The size of the code, the output and the help, from 8 to 48 |
| `toolbar` | `false`: the toolbar is hidden |
| `every_version_days` | Every version of a file's last days is kept, this many days |
| `days` | After them the last version of each day is kept, up to this many days in all. 0 in this one and the one above turns the history off |
| `versions` | The most versions of a file. `null`: no limit |
| `megabytes` | The most space for the versions of a file, compressed |
| `tidy_lines` | `true`: each line you typed in is laid out as Format This File does, once the cursor has left it and the program has no syntax error |
| `include_lines` | `ask`: after a rename or a move the IDE asks whether to change the `$INCLUDE` lines that name the file. `always`: it changes them |

Only days on which the file was saved count, so an old project keeps its history. The file is read when the IDE
starts. A value that is not understood counts as its default, or as no limit for `versions`, and the status line
names it.

## What is not done

- Pause while a program waits, in `_LIMIT`, `_DELAY`, `SLEEP` or `INPUT`, stops it but shows no line and no values. Most
  programs with a window wait in `_LIMIT` nearly all the time. A breakpoint in their loop, which can be set while they run,
  does stop them at its line. The cause is in the debug adapter of QB64Rust 0.11.0 (`qb64rust dap`); its next release
  shows the line.
- Opening a folder that holds a Git repository runs `git status` there, if Git is installed. That repository's own settings
  can make Git start a program. So open a downloaded folder that came with a `.git` only if you trust where it came from. The
  IDE does not ask.
- Changing files in the tree has no undo. A rename is undone by a rename, and a deletion from the Recycle Bin.
- An Immediate tab, for a statement or an expression typed at a stopped program. Watch takes names only.
- The examples on the help's pages have no colors.
- The first build's toolchain download. If the C++ toolchain is missing, the build's error says so; run
  `qb64rust toolchain install` once.
- Linux: it builds and its window opens in WSL (Ubuntu 24.04), but the server and a build have not been tried
  there. macOS has not been tried.

## Tests

```
cargo test
```

The tests cover the server's message format, the reading of the compiler's output, the help's pages
and search, the contrast of the colors, the settings file and the choice of completions.

The window has tests of its own in `src/window_tests.rs`, `src/files_tests.rs`, `src/tools_tests.rs`,
`src/typing_tests.rs`, `src/running_tests.rs`, `src/help_tests.rs`, `src/settings_tests.rs`, `src/opening_tests.rs`,
`src/installation_tests.rs`, `src/breakpoints_tests.rs`, `src/debugging_tests.rs`, `src/plain_text_tests.rs`,
`src/files_panel_tests.rs`, `src/find_files_tests.rs`, `src/window_layout_tests.rs`, `src/files_marks_tests.rs` and
`src/files_changing_tests.rs`.
They open the real window headless, through gpui-kit's test support, and drive it with clicks and keys: the first file holds the menus, the
panels, Esc, Save, Save As, Open, Problems and Output; the second holds tabs, the session across a restart, changes
on disk, the history and encodings; the third holds the Outline, rename, all uses, quick fixes, format and the
parameter hint; the fourth holds the help while typing; the fifth holds the Run menu, console programs and the scratch program;
the sixth holds the help and its examples; the seventh holds the settings, the look and expanding the selection; the eighth holds files handed over by Windows;
the ninth holds About, the check of the installation and the new version; the tenth holds the breakpoints; the eleventh
holds the stops, the steps, the call stack and the values; the twelfth holds files that are not BASIC; the thirteenth
holds the Files view; the fourteenth holds Find in Files and Replace; the fifteenth holds the icons, the toolbar, the path
above the code and the status line; the sixteenth holds Find a File and the marks in the tree; the last holds making,
renaming, moving and deleting files, and the offer to change the lines that include them. Deletions go to a stand-in, never
to the real Recycle Bin.
They need no `qb64rust` and open no file dialog: the window is given a setup
with no compiler, dialogs that answer at once and stand-ins for the language server and the debugger (`src/setup.rs`). `src/library_tests.rs` checks that gpui-kit's menu
bar and tab bar still work headless.

The screenshot tests in `src/screenshot_tests.rs` draw the same window to an image, with no screen, and check
what only a picture shows: where things are drawn, and that text is drawn at all. Each saves its picture in
`target/screenshots/`. gpui draws to an image only on macOS and Linux, so on Windows the tests give it wgpu's
renderer and text system, as gpui's Linux build uses; the IDE itself draws with Direct3D 11 and DirectWrite.
The pictures show the IDE's layout with text measured by another text system, so what is sized by its text,
such as a button or a tab, can be a few pixels off from the real window. The first build of the tests
compiles wgpu, about eight minutes on this machine.

What those tests leave out, the language server, the debugger, a real build and the system's file dialogs, is checked by
hand through gpui-kit's driver: `cargo build --features driver`, then the debug build started with
`GPUI_KIT_DRIVER=stdin` takes keys, text, pointer moves and screenshots from a script on its standard input.
The driver cannot reach the system's file dialogs: they were filled in through Windows UI Automation and
window messages. A window started by the driver is never the active one, and on Windows a file dialog then
opens, and its answer arrives, only at the next key the driver sends. In a window started as a user starts it,
a real Ctrl+S opened the dialog in 202 and 464 ms (2026-12-21).

## Installer

`installer\` builds a Windows installer with Inno Setup 7: `python installer/build.py`. It holds the IDE,
QB64Rust's compiler and libqb from its release zip, the help and the C++ toolchain, 92.1 MB in all,
and installs them for the current user with no administrator prompt and no network. `installer\README.md` says
how to build it, how to try it in Windows Sandbox, and what was measured.

`.github\workflows\release.yml` builds it on GitHub: started by hand it gives a candidate to try, and on a tag it
publishes the release.

## License

MIT, as QB64Rust.
