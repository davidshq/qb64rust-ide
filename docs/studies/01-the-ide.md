# 01. The IDE: who it is for, what it looks like, and the order to build it

**Status:** Written by Claude on 2026-12-21, at the user's request:
"we need to create a new study that outlines what we are going to do with the IDE. We need to think through
what it looks like … We need to keep BASIC and simplicity principles in mind, what we are trying to
accomplish. The panel should contribute."

The recommendations and the judgments are Claude's, and the panel is role-played by Claude. What the user has
decided is in `docs\DECISIONS.md`. Everything else is a proposal.

**The mockups are in `01-mockups\index.html`.** Open the file in a browser. It has 15 screens, each a
drawing of the IDE's window with numbered notes, and a switch for a light, a dark and a classic blue theme.
Two files beside it hold later drawings: `window-like-vscode.html` the window of today (§5), and
`projects-tests-changes.html` projects, tests and changes.

This study replaces QB64Rust's study 72 (`..\QB64Rust\docs\studies\archive\72-own-ide.md`), which asked
whether to build an IDE and on what.

## 1. Short answer

- **It is a full IDE for anyone who writes BASIC**, from a first `PRINT` to a game of forty files. Nobody is
  sent elsewhere to get work done (§2, the user's rulings).
- **Simple does not mean small here.** It means that each part is clear, each part stands alone, and a part
  shows when it is used. Wirth, 1974: "Do not equate simplicity with lack of structure … but rather with
  transparence, clarity of purpose, and integrity of concepts."
- **One window that grows with the program** (§5, and the mockups). It opens as an empty editor with a menu
  bar, the Files panel and a status line. The debugger, tests, find in files and settings are all in it. Each
  other panel appears when it is first used and stays where it was put.
- **Nine rules decide how a feature is built** (§4), from Kemeny and Kurtz, Hoare, Wirth, Knuth, Brooks,
  Hickey, Hunt and Thomas, Steele and others. The rules say how, not whether: §6 is the whole feature list.
- **The order** (§8): the everyday window, the Windows installer, the debugger, the Files panel, changes
  and history, tests, projects, the small tools, then Linux and macOS. Each step ends in an IDE that is whole at its size.

## 2. What is decided

The user's decisions are in `docs\DECISIONS.md`. The ones this study rests on: the IDE is for anyone and is
full-featured, it is native Rust on gpui in a repo of its own beside the VS Code extension, and Windows comes first.
Two older ones are only in QB64Rust's `docs\DECISIONS.md`:

- The purpose of the whole project: "a QB64 programmer installs one thing … and has an editor, a compiler and a
  debugger" (2026-10-26).
- QB64pe's text-mode IDE is not ported (2026-10-02).

Why an IDE at all, in the user's words: "VSC is good, but it's also not super beginner friendly"
(2026-12-20), and "Part of BASIC is how easy and intuitive it is to use, and VSC doesn't feel 100% easy and
intuitive" (2026-11-25).

## 3. Who it is for, and what "enough" means

**Anyone who writes BASIC.** Three people stand for the range, and the IDE must suit each without a mode or a
setting that tells them apart:

1. **A person new to programming**, with the tutorial open.
2. **A returning BASIC programmer**, who knew QBasic or QB64, has `.bas` files, and presses F5, F1 and F2
   without reading anything.
3. **A person at work on a large program**: many files, tests, a debugger used daily, a history of changes.
   Today that is us, on the game ports.

The VS Code extension stays, for people who prefer VS Code. The IDE is not a step on the way to it.

**The test of enough.**

- **A day's work.** We do a day of work on Civil War Strategy in it, with its many files, its tests and the
  debugger, and do not open VS Code. Knuth's lesson from TeX applies: the designer "must not only be the
  implementor and the first large-scale user; the designer should also write the first user manual".

The IDE is full-featured when it passes. It does not pass today.

## 4. The rules

The sources are the notes in `..\basic-renaissance\`, which quote the originals and give their references:
`04-kemeny-and-kurtz-after-1964.md` (Kemeny and Kurtz) and `05-voices-for-simplicity.md` (all the others).
The readings of what each voice means for an IDE are Claude's. Most of these voices wrote about languages,
not tools.

| | Rule | From | What it means here |
|---|---|---|---|
| 1 | **One window; no separate windows or tools; a panel appears the first time it is used** | Kemeny and Kurtz, rule 3: "if there was a price, it was paid by the expert, not the novice". Thomas: "beginners need to be guided, while experts need to be left alone", and his answer is to offer both in one system. Pike: "Simplicity is the art of hiding complexity" | The first start is an empty editor with the Files panel, which is the one exception (user, 2026-12-29). The debugger's panels come with Step. Nothing has to be switched on first, and nothing is taken away |
| 2 | **No modes.** One IDE, the same for everyone | Hoare: a user taught a subset who "accidentally invokes some feature … that he does not know" gets a message he cannot understand | No beginner mode, no levels, no "advanced" switch. A panel that has not shown yet is one menu item away, and behaves the same for everyone |
| 3 | **Ready to type, and quick to answer** | Kemeny and Kurtz, rules 1, 4 and 6. Hejlsberg on Turbo Pascal: "When you typed your code, you wanted to run it immediately" | No welcome page, no question before the first run. F5 runs a program that was never saved. A wait of more than a second says what it is waiting for |
| 4 | **Everything needed is inside it** | The requirement Kemeny agreed to: "The computer should contain its own instructions". Gleam: compiler, build tool and formatter "all built in". Knuth chose a worse language because it "blended best with the debugging system". Steele: "A small programming language just won't cut it" | The compiler, the debugger, the tests, the formatter, the whole reference, the tutorial and the examples are in the one install, and work without a network. This is the rule that makes it full-featured |
| 5 | **It hides the machine, never the program** | Kemeny and Kurtz, rules 7 and 8. Brooks: a tool can remove only accidental difficulty. Wirth against hiding "what is going on" with the intention of "not bothering the programmer with details" | No toolchain to install, no path to set, no launch file. But the build's log, the generated C++ and where the time goes can always be looked at |
| 6 | **It answers in plain words, in one place, and never silently** | Kemeny and Kurtz, rule 5. Czaplicki: show "the code exactly as you wrote it" and give every message "a useful hint". The Zen of Python: "Errors should never pass silently". Knuth: "It's a real art to compose meaningful error messages" | One status line says "OK" or the first error. Every failure of the IDE itself (a save, the server, a dialog) is said there too |
| 7 | **One obvious way to each thing** | The Zen of Python: "one-- and preferably only one --obvious way to do it". Dijkstra on PL/I: "flying a plane with 7000 buttons, switches and handles" | Every command is in one menu, with one key. The toolbar holds only what is used every few minutes. Three panels, each with one kind of content (§5) |
| 8 | **Each part stands alone, and one engine knows the language** | Hickey: simple means not braided together. Hunt and Thomas: "Eliminate Effects Between Unrelated Things", and every piece of knowledge has one authoritative place. Wirth: two "seemingly harmless" features combined "may suddenly have disastrous effects" | Closing any panel changes nothing else. Everything about BASIC comes from `qb64rust lsp`, `qb64rust dap` and `qb64rust`; the IDE holds no second copy. When it needs to know something new, the server gains a request, and the VS Code extension gains it too |
| 9 | **Grown, not built, and we use it** | Brooks: "grown, not built". Steele: "The language must start small, and the language must grow". Knuth: the designer is the first large-scale user. Thomas: "Any project that starts by writing a framework will never finish writing the framework". Wirth: one person should understand the whole | Each step of §8 ends in an IDE that is whole at its size. No plugin framework before there are features to plug in. The game ports are built in it. The line count is reported at each release (§7 has today's) |

### Where the voices pull apart, and what is chosen

- **Lean, or full?** Wirth blames vendors who "uncritically adopt almost any feature that users want", and
  would offer "only a basic system with essential facilities". Steele answers that a small system cannot do
  today's work and must be built to grow. And the note's own evidence is that simplicity alone does not win
  users: "The tools around a language can matter more than the language." **Chosen: full.** Wirth's part
  that is kept is the discipline: each feature has a reason, one place, and no effect on the others 
  (rules 7, 8 and 9).
- **Simple, or easy?** Hickey: easy means familiar, and is "a relative term: easy for whom?" An IDE that is
  only easy for the first hour is in the way afterwards. **Chosen: simple in Hickey's sense**, parts that
  are not braided together, which is what lets the same window serve all three people of §3.
- **A subset for beginners?** Hoare says a subset fails when the rest intrudes. Hedy teaches by levels that
  the tool enforces. **Chosen: no levels in the IDE** (rule 2). What a beginner does not use is out of
  sight, not switched off.
- **Should the editor tidy code unasked?** Wirth calls editor wizards that capitalize words unasked "a bad
  idea". QuickBASIC's editor did it, users expect it. **Chosen: tidying each line is off by default**.
- **Is a setting a feature?** Knuth of C++: when the designers "had two competing ideas … they said 'OK,
  we'll do them both'". **Chosen: few settings.** A setting is added when people are seen to want opposite
  behaviors, not to avoid a decision.

## 5. What it looks like

The layout is VS Code's, with a few exceptions (user, 2026-12-29). `01-mockups\window-like-vscode.html` draws it, and
`03-other-ides-ui.md` §5 lists the choices. Screens 1 to 9 of `01-mockups\index.html` show an earlier layout: what each
panel holds is still right there, but not its place. In short:

```
+---------------------------------------------------------------------------+
| File  Edit  Search  View  Run  Debug  Tools  Help                         |  the menu bar: every command
| [ Run F5 ] [ Step F10 ] [ Test ]  New  Open  Save   Examples  Help F1      |  the toolbar: the daily ones
+--+--------+-------------------------------------------+-------------------+
|  | LEFT   |  tabs                                     |  RIGHT            |
|F | Files  |  folder > file > SUB                      |  Help             |
|S | and    |                                           |  Examples         |
|D | Outline|            the code                       |  Variables, Watch |
|  | to move+-------------------------------------------+  to read beside   |
|? | around |  BOTTOM: Problems, Output, Tests:         |  the code         |
|* |        |  lists that point into the code           |                   |
+--+--------+-------------------------------------------+-------------------+
|  branch   0 errors   OK, or the first error              Line 3, Col 5    |  the status line
+---------------------------------------------------------------------------+
```

- **A column of icons at the left** chooses what the left panel shows: Files, Search, or Run and Debug. Help and Settings
  are at its foot. The Outline, which lists the SUBs, is below the tree of files.

- **Always there:** the menu bar, the icons, the tabs, the code and the status line. The toolbar is there too, and can be
  hidden: Run then stands at the right of the tabs. The first start shows the Files panel.
- **Three panels, each with one job** (rule 7). Left: moving around the program (Files with the Outline, Search with its
  results, and Run and Debug with the call stack and the breakpoints). Right: what is read beside the code (Help with its
  examples, History, Settings, and
  Variables and Watch while stepping). Bottom: lists, the
  program's output and input (Problems, Output, Tests, and the Immediate tab while debugging).
  The left panel is open at a start unless the user closed it. The others are closed until something opens them. Each
  remembers its size, and closes with Esc, and with its ✕ or, at the left, a second click on its icon.
- **The menu bar is where everything lives**, as in QBasic and QB64pe, with each key written beside its
  command. The toolbar repeats only the daily ones, with a word on each button. A command list on a key
  finds any command by typing (mockup 6); it is a second way in, never the only one. Files are found in a box
  above the tree, also on Ctrl+P.
- **The keys are today's common ones**: F5 run with the debugger and continue, Ctrl+F5 run without
  it, F10 step over, F11 step into, Shift+F11 step out, Shift+F5 stop, F9 breakpoint, F12 go to definition,
  F2 rename, F1 help. The debugger's keys are Visual Studio's, checked in its documentation (the design of
  `debugger`). QB64pe's keys are a key set to choose: F2 the SUBs list, F8 step over,
  F7 step into, F6 step out (`..\QB64pe\source\ide\ide_methods.bas`, lines 247 to 345 and 6348 to 6378). F1 is
  help for the word at the cursor there too (line 2843).
- **Where the program runs:** in its own window, as today. It is the real program, with its real size, keys
  and sound. A program that writes to a console shows its text in Output.
- **A program of several files.** Run always runs the program, whichever file is in front. The toolbar
  names the program when the folder holds more than one.
- **Settings are two forms** (mockup 7). The program's is a form over `qb64rust.toml`, the file the
  compiler, the formatter and VS Code already read. The IDE's own is short: theme, font, tidying, keys.
- **The look.** Light, dark, and a classic blue theme for those who want QBasic's screen. Windows' own
  setting chooses between light and dark at first.

## 5a. What came from other BASIC IDEs

The first draft followed QuickBASIC and QB64pe too closely. Eight other BASIC IDEs, read on 2026-12-21, changed six
things in it. What each IDE has, how each handles F5, and the sources are in `docs\archived\devnotes-completed.md`,
"What other BASIC IDEs do". Items 1 to 3 are the user's decisions of 2026-12-21; items 4 to 6 are Claude's proposals.

1. **The keys** are today's common ones by default (§5).
2. **F5 runs with the debugger, and Ctrl+F5 without** (§5). F5 stops at a breakpoint or a runtime error. The window
   changes only when the program actually pauses, so a run with no breakpoints looks as one with Ctrl+F5. F5 always
   uses a debug build: it takes as long to build as a plain one and runs as fast, and starting the debugger takes up to
   about a second (measured on 2026-12-27, the change `debugger`).
3. **An Immediate tab in the bottom panel**, where a statement is typed at a paused program, over an evaluator of BASIC
   of QB64Rust's own in `qb64rust dap`. The evaluator parses the line with QB64Rust's parser, reads and writes
   variables through `lldb`, and computes the value itself, as Delve does for Go. Calling the program's own SUBs and
   FUNCTIONs from it comes later. *Instead of* translating the line to C++ for `lldb`'s compiler, which depends on
   `lldb` handling libqb's types.
4. **Help while typing**: the closing line of a block, and snippets. Built.
5. **How often each line ran, in the margin**, in step 6, from `qb64rust --coverage`. It writes a text file with one row
   per statement: the file, the line, the column and the count (`..\QB64Rust\tools\coverage\README.md`).
   A report of time per SUB still needs work in QB64Rust.
6. **The form designer stays later, but the window has a place for it**: a tab in the middle, with its toolbox and its
   properties in the right panel, as in Xojo. Mockups 13 to 15 show it. It needs its forms runtime first
   (`..\basic-renaissance\09-form-builder.md`).

**Not taken:** panels that can be dragged anywhere and layouts to save, as in twinBASIC. Rule 7 keeps three panels with
one job each. A second window for a second screen is worth having.

## 6. The whole feature list

Mockup 9 shows this list as the IDE's menus. "Have" says what QB64Rust already supplies, so that the IDE's
part is a window over it. A row moves from §6a to §6b when it is built.

## 6a. Still to build

The step is §8's. "Not placed" means that the user chose the feature on 2026-12-29 (`03-other-ides-ui.md` §5) and no step
holds it yet.

| Area | Features | Have | Step |
|---|---|---|---|
| **Editing** | Split editor: the code in two panes, to see two files, or two places in one file (§12), at once | | 4 |
| | Bookmarks: mark a line, and jump between the marked lines | | 6 |
| | The first line of a long SUB stays at the top while scrolling (Sticky Scroll) | The SUBs of a file: `qb64rust lsp` | Not placed |
| **Moving around** | The command list: find any command by typing part of its name | | 4 |
| **Running** | Run in the browser: build the program as a web page and open it | `qb64rust --target wasm`, `qb64rust serve` | 4 |
| | How often each line ran, shown in the margin (§5a) | `qb64rust --coverage` | 6 |
| | A report of the time per SUB (Knuth's request of every compiler) | Not built in QB64Rust | Later |
| **Debugging** | The Immediate tab: a statement or an expression typed at a paused program (§5a) | Watch takes names only; an evaluator of BASIC expressions is a row of QB64Rust's `someday\tools.md` | 3, after the evaluator |
| | A condition on a breakpoint, as a sentence under its line: "Stop only when" | `qb64rust dap` | Not placed |
| | Changing the code of a running program (§5a) | Not built. A program is compiled through C++, so this needs a study | Later |
| **Testing** | The tests as a tree at the left and the failures in a list at the bottom, run all or one, the failed line, step through a test | `qb64rust test --format json` | 5 |
| **Projects** | New project, the program's settings as a form, choose the program, clean the build files | `qb64rust init`, `qb64rust.toml` | 4 |
| **The IDE's own** | Key sets and changing a key | | 4 |
| **Small tools** | The ASCII chart and key codes, the color mixer, a calculator for BASIC expressions, hearing a `PLAY` string and seeing a `DRAW` string, line-number tools, export as HTML, print, the generated C++, converting a QuickBASIC 4.5 binary file | QB64pe's IDE has the first four. `qb64rust --dump cpp` | 6 |
| **Changes** | What changed since the last save and the last commit, commit, the history of a file. The form is VS Code's: the lists Staged Changes and Changes, and a Timeline | Git, if it is installed. Not designed | 7 |
| **Later, from the survey** (§6c) | Prefixes in the command list (`@` a SUB, `:` a line). Each variable's value shown after the line that used it, at a stop. Release notes shown after an update. Sharing a program in one step, as an `.exe` or a web page. A plotter of the numbers a program prints. A spelling check of comments and strings only. A list of the keys that can follow the first key of a chord. Tests rerun on save, with coverage in the margin. A board of builds and test runs by state. A list in `README.md` of what does not work yet | | Later, each placed when its step is planned |
| **Later, each with a study first** | The form designer (`..\basic-renaissance\09-form-builder.md`). Libraries and packages (QB64Rust's `studies\50`). An assistant that speaks the Agent Client Protocol and works on a copy of the program (mockups 10 to 12; its study is `04-assistant.md`). Add-ins (`02-extensions.md`, a draft). Translations of the IDE's own text | | Later |

**Not in the list, and why:** a terminal. Run, Step, Test and the Output panel are what a terminal would be
used for here. It is in `docs\TODO.md`, until someone is seen to need it (rule 9).

## 6b. Built

| Area | Features | Have |
|---|---|---|
| **Editing** | Undo, find and replace, folding, several cursors | The editor component |
| | Colors, errors as typed, completion, hover, go to definition | `qb64rust lsp` |
| | Rename, find all uses, the parameter hint, quick fixes, format | `qb64rust lsp`, the formatter |
| | Tidy each line (off by default), comment and uncomment | The formatter |
| | The closing line of a block added (`END SUB`, `NEXT`), and code snippets (§5a) | `textDocument/onTypeFormatting`, `qb64rust/snippets` |
| | Expand the selection to the enclosing block (`IF … END IF`, `SUB … END SUB`) on one key, and shrink it back (§6c) | `textDocument/selectionRange` |
| | Tabs, go back and forward, go to line | |
| | Code page 437 and UTF-8 files, and converting between them | `qb64rust/documentEncoding`, `qb64rust/declaredEncoding` |
| **Moving around** | The SUBs list of the whole program | `workspace/symbol` |
| | The folder's files, recent programs, find and replace in files | |
| **The window** | The layout of §5: the column of icons, the Outline, the Search view, the toolbar that can be hidden, the path above the code, the status line with the branch, the errors and the cursor's place | |
| **Files** | New file, new folder, rename, move, copy and delete in the tree. After a rename or a move, the offer to change the `$INCLUDE` lines that name the file | `workspace/willRenameFiles` of `qb64rust lsp`, for the `$INCLUDE` lines |
| | A box that finds a file by its name, also on Ctrl+P. Marks in the tree for errors, Git's state and the program that Run starts. One tab that the next click in the tree reuses | Git, if it is installed |
| **Running** | Run, build only, check without building, the command line, the Output panel | `qb64rust` |
| | A scratch program: code that runs without being saved as a file or a project (§6c) | `qb64rust` |
| **Debugging** | Start paused, step over, into and out, run to the cursor, breakpoints, variables, watch, the call stack, change a value, stop where a runtime error happens | `qb64rust dap` |
| **Help and learning** | The word's page beside the code | The reference's pages |
| | Where each word comes from, in hover and completion: QuickBASIC 4.5, QB64pe or QB64Rust (§6c) | `qb64rust lsp`, from QB64Rust's `tools\reference\words.toml` |
| | Contents, index and search of the whole reference; the tutorial; the cookbook; the topic guides | `..\QB64Rust\docs\reference`, `docs\guide` |
| | Examples to open; "Run this example" and "Put it in my program" on a help page | The reference's examples with recorded output |
| **The IDE's own** | Theme, font size, the session restored at the next start | |
| | Work is never lost: closing never asks to save, and unsaved changes come back at the next start (§6c) | |
| | A local history: each saved version of each file, kept by the IDE without Git, to compare and restore (§6c) | |
| **Getting it** | One installer with the compiler and its C++ toolchain inside; a check for a new version | QB64Rust's release files |
| | A health check: the compiler found, the C++ toolchain present, the server running, the help in place, and for each failure what to do (§6c) | `qb64rust toolchain` |

## 6c. What the survey of 62 IDEs added

`..\basic-renaissance\25-ide-survey\` looks at 62 IDEs and editors, one file each, with an analysis in its
`README.md`. On 2026-12-21 the user took its panel's six picks into §6:

| Feature | Seen in (the survey's file) | Why now |
|---|---|---|
| Closing never asks to save, and unsaved changes come back | Sublime Text (`56`), Notepad++ (`42`) | Losing work drives a newcomer away; nothing is needed from QB64Rust |
| A local history of each file, without Git | JetBrains (`01`), Passenger (`19`), ecode (`40`) | The same |
| A health check of the toolchain | Neovim's `:checkhealth` (`41`) | A failed setup is the other thing that drives newcomers away; it belongs with the installer |
| Expand the selection to the enclosing block | Ki (`39`), Helix (`37`), VS Code, JetBrains | Cheap once the server answers `selectionRange`, and BASIC's blocks are long |
| A scratch program | FBIde's quick-run (`26`), GNOME Builder's drafts (`46`), Xcode's `#Playground` (`57`) | The first thing a newcomer or a class does |
| Where each word comes from | Android Code Studio's "since" and "deprecated" (`24`) | Shows a QB64pe user what is QB64Rust's own |

The survey's other ten ideas are in §6a's "Later, from the survey" row. Its section 7 discusses, for later, a
form designer, AI agents, an IDE in the browser and a live session beside the editor; section 6 lists what
to avoid.

## 7. What it is today

- **Built:** the rows of §6b. `README.md` describes them, with the menus and what each panel holds; the
  specs are in `openspec\specs\`. The toolbar has five buttons, which are the debugger's while a program is stopped.
- **Measured on Windows:** the exe is 35.2 MiB (a build of 2026-12-27). The window appears in about 350 ms. Typing at the end of a
  5,085-line program is no slower than in a one-line program. With 20 files of 2,000 lines open at the last
  close, a debug build answers its first command 0.7 s after the start, against 0.4 to 0.5 s with one file
  (2026-12-23).
- **Search:** Find in Files looks through the 266 text files of Civil War Strategy in 0.1 to 0.15 s, in a release
  build (2026-12-28). One first search took 2.9 s, while a compile was running.
- **Size:** 34,609 lines of Rust in 71 files, tests included (2026-12-29).
- **Tests:** 648, of which 431 drive the whole window headless. `README.md` says what they cover and what is still
  checked by hand.
- **The Windows installer:** 92.1 MB. `installer\README.md` says what it does and what was measured.

## 8. The order to build it

Each step is an OpenSpec change in this repo, or several. The efforts are estimates in Claude's time, not
measurements.

The numbers name the steps; they are not the order of what is left. That order is Changes (7), Tests (5), then Projects
(change 2 of step 4) (user, 2026-12-29). Claude's proposal for
the rest: changes 3 and 4 of step 4 come next, then steps 6 and 8. Conditions on breakpoints and Sticky Scroll have no
place yet; `03-other-ides-ui.md` §5 recommends them before Changes.

| | Step | Status | What it holds | Effort |
|---|---|---|---|---|
| 1 | **The everyday window** | Done | The menu bar and the three panels. Tabs. The SUBs list. Rename, find all uses, the parameter hint, quick fixes, format and tidying. Code page 437. Output. Help's contents, index and search; the tutorial; examples that run. Themes, font size, the session. Tests of the window, written first. From §6c: work never lost, the local history, expanding the selection, the scratch program, where each word comes from | About eight sessions, and about two more for §6c's five |
| 2 | **The Windows installer** | Done: 0.1.0, 2026-12-27 | One file with the IDE, `qb64rust`, its C++ toolchain, the reference, the guide and the examples, built by Inno Setup 7 from the trial's script (`installer\`). The health check (§6c). A Start menu entry. `.bas` files open in it if the user agrees. A first release on GitHub | About three sessions, and a check on a clean Windows (`installer\sandbox\`) |
| 3 | **The debugger** | Done, except the Immediate tab, which waits for QB64Rust's evaluator (§9) | §6b's Debugging row and the Immediate tab, over `qb64rust dap` | The Immediate tab: not estimated |
| 4 | **Projects** | In progress: 1 of 4 changes done | The four changes in the table below | About six sessions |
| | **The Files panel and the new window** | Done: `window-and-files` | §6b's rows for the window and for files | |
| 5 | **Tests** | Not started | The Tests panel over `qb64rust test`, and stepping through a test | About two sessions |
| 6 | **The small tools** | Not started | §6a's Small tools row, bookmarks, and how often each line ran, in the margin | About four sessions |
| 7 | **Changes** | Not started | A design first: what the IDE shows of Git, and what it does when Git is not installed | Not estimated |
| 8 | **Linux, then macOS** | Not started | The server and a build tried on Linux, then its package. macOS after | Not estimated |

After step 5 we try the day's work of §3.

**Step 1 was eight OpenSpec changes**, now in `openspec\changes\archive\`: `window-frame`, `installer-trial`,
`files-and-session`, `code-tools`, `typing-aids`, `run-commands`, `help-and-learning` and `look-and-settings`.

**Step 4 is four OpenSpec changes** (2026-12-28). The last three have no names yet, and their order is a proposal:

| | Change | What it holds (§6's rows) |
|---|---|---|
| 1 | `files-and-search` | The Files panel, files that are not BASIC as plain text, find and replace in files. Done |
| 2 | | New project, the program's settings as a form, choose the program, clean the build files |
| 3 | | The command list, key sets and changing a key |
| 4 | | The split editor, run in the browser |

**What stays after the writing:** the user's time to look at each screen, likely twice; a build and a test
run of the IDE at each release; gpui and `gpui-component` to keep current, on released versions only, while gpui is still before 1.0;
and signing. An unsigned installer gets a warning from Windows SmartScreen. A certificate costs money each
year and is the user's to buy; the price was not checked.

**The version.** The IDE has its own version, 0.x. Each release names the QB64Rust version inside it.

## 9. What QB64Rust supplies

The IDE asks; QB64Rust answers (rule 8). What it still has to supply, and the state of each part, is the table in §3
of its `docs\studies\73-ide.md`. One thing waits on it: step 3's Immediate tab needs the evaluator of BASIC expressions
and assignments in `qb64rust dap` (§5a item 3). Watch would use it too.

The IDE's next release needs a QB64Rust release whose `qb64rust lsp` answers `workspace/willRenameFiles`: without it a
rename does not offer to change the `$INCLUDE` lines.

One part still to build here has what it needs, step 5's Tests panel: `qb64rust test --format json` writes each test's
result as the test ends (`crates\driver\src\main.rs`).

## 10. The panel

The panel recommended the list of §6 and the order of §8. Its review of 2026-12-21 is in
`docs\archived\devnotes-completed.md`, "The panel on the IDE's study".

## 11. Questions for the user

None is open. The user's answers of 2026-12-21 and 2026-12-29 are in `docs\DECISIONS.md`.

## 12. Not checked

- Whether the editor of `gpui-component` can show one file in two panes, for the split editor of step 4, and whether it
  lets the IDE draw Sticky Scroll.
- What a browser says while it downloads the installer, and whether Smart App Control blocks it. Why one of the
  trial's sandbox runs stalled in its first build (`docs\archived\devnotes-completed.md`).
- A build by a real Windows user whose profile path has a space. An install into a folder with a space builds.
- How long a build takes after the first one, as the user of the IDE sees it.
- The server and a build on Linux. macOS at all.

## 13. Sources

- QB64Rust's study 72, "An IDE of our own": `..\QB64Rust\docs\studies\archive\72-own-ide.md`. The ways to
  build an IDE, what FBIde and VisualFBEditor teach, the prototype's four answers, and its list of sources.
- QB64Rust's study 55, "Making the editor feel like BASIC":
  `..\QB64Rust\docs\studies\55-editor-experience.md`. What is hard in VS Code, and the panel's mockups.
- `..\basic-renaissance\04-kemeny-and-kurtz-after-1964.md`: the eight design rules of *Back to BASIC*
  (1985), Kurtz's memo of 1963, and the six requirements.
- `..\basic-renaissance\05-voices-for-simplicity.md`: Hoare (1973), Dijkstra (1972), Wirth (1974, 1995 and
  later), Knuth, Brooks (1986), the Zen of Python, Hunt and Thomas, Hickey (2011), Pike (2015), Czaplicki
  (2015), Hejlsberg (2026), Hedy (2020), Gleam, Steele (1998), and the section "The evidence against".
- QB64Rust's manual, for `qb64rust test` and `qb64rust.toml`: `..\QB64Rust\docs\MANUAL.md`.
- The tutorial: `..\QB64Rust\docs\guide\tutorial\`.
