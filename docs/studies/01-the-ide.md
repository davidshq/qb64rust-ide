# 01. The IDE: who it is for, what it looks like, and the order to build it

**Status:** the user answered §11 on 2026-12-21; the answers are in `docs\DECISIONS.md`. Written by Claude on 2026-12-21, at the user's request:
"we need to create a new study that outlines what we are going to do with the IDE. We need to think through
what it looks like … We need to keep BASIC and simplicity principles in mind, what we are trying to
accomplish. The panel should contribute."

The recommendations and the judgments are Claude's, and the panel is role-played by Claude. What the user has
decided is in §2 and is marked so. Everything else is a proposal.

**The mockups are in `01-mockups\index.html`.** Open the file in a browser. It has nine screens, each a
drawing of the IDE's window with numbered notes, and a switch for a light, a dark and a classic blue theme.
They are drawings in HTML and CSS, not the IDE.

This study replaces QB64Rust's study 72 (`..\QB64Rust\docs\studies\archive\72-own-ide.md`), which asked
whether to build an IDE and on what. That is answered. This one says what the IDE is.

## 1. Short answer

- **It is a full IDE for anyone who writes BASIC**, from a first `PRINT` to a game of forty files. Nobody is
  sent elsewhere to get work done (§2, the user's rulings).
- **Simple does not mean small here.** It means that each part is clear, each part stands alone, and a part
  shows when it is used. Wirth, 1974: "Do not equate simplicity with lack of structure … but rather with
  transparence, clarity of purpose, and integrity of concepts."
- **One window that grows with the program** (§5, and the mockups). It opens as an empty editor with a menu
  bar and a status line. Files, the debugger, tests, find in files and settings are all in it. Each panel
  appears when it is first used and stays where it was put.
- **Nine rules decide how a feature is built** (§4), from Kemeny and Kurtz, Hoare, Wirth, Knuth, Brooks,
  Hickey, Hunt and Thomas, Steele and others. The rules say how, not whether: §6 is the whole feature list.
- **The order** (§8): the everyday window, the Windows installer, the debugger, projects, tests, the small
  tools, changes and history, then Linux and macOS. Each step ends in an IDE that is whole at its size.

## 2. What is decided

All by the user, on the dates given. The first six rows are also in QB64Rust's `docs\DECISIONS.md`; all are
in this repo's `docs\DECISIONS.md`.

| Decision | The user's words |
|---|---|
| The purpose of the whole project: "a QB64 programmer installs one thing … and has an editor, a compiler and a debugger" | 2026-10-26 |
| QB64pe's text-mode IDE is not ported | 2026-10-02 |
| There is an IDE of our own beside the VS Code extension, which stays | 2026-12-21: "Yes" |
| It is built on gpui, native Rust, with the code editor of `gpui-component` | 2026-12-21: "gpui" |
| It lives in this repo, apart from QB64Rust | 2026-12-21: "we will not move the ide into the main repo" |
| Windows comes first | 2026-12-21: "Windows is first" |
| **It is for anyone, and it does not send people to VS Code** | 2026-12-21: "I don't think we want to move people to VS Code? The editor should be an experience for anyone who wants it." |
| **It is a full-featured IDE** | 2026-12-21: "We want a full-featured IDE, not some crippled beginner toy." |
| **Its default keys are today's common ones**, not QB64pe's | 2026-12-21: "default keys should be today's common ones" |
| **F5 runs the program with the debugger, and Ctrl+F5 without** | 2026-12-21: "yes, F5 with debugger, Ctrl+F5 without" |
| **Six features from the survey of 62 IDEs join §6**, and the survey's other ideas go into §6's "Later" rows (§6a) | 2026-12-21: "add the panel's picks to the IDE study" |

The last two rows corrected this study's first draft, which put the beginner first, sent everyone else to
VS Code, and had a table of features left out.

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
| 1 | **One window; no separate windows or tools; a panel appears the first time it is used** | Kemeny and Kurtz, rule 3: "if there was a price, it was paid by the expert, not the novice". Thomas: "beginners need to be guided, while experts need to be left alone", and his answer is to offer both in one system. Pike: "Simplicity is the art of hiding complexity" | The first start is an empty editor. The Files panel comes with a folder, tabs with a second file, the debugger's panels with Step. Nothing has to be switched on first, and nothing is taken away |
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
  users: "The tools around a language can matter more than the language." **Chosen: full, by the user's
  ruling.** Wirth's part that is kept is the discipline: each feature has a reason, one place, and no effect
  on the others (rules 7, 8 and 9).
- **Simple, or easy?** Hickey: easy means familiar, and is "a relative term: easy for whom?" An IDE that is
  only easy for the first hour is in the way afterwards. **Chosen: simple in Hickey's sense**, parts that
  are not braided together, which is what lets the same window serve all three people of §3.
- **A subset for beginners?** Hoare says a subset fails when the rest intrudes. Hedy teaches by levels that
  the tool enforces. **Chosen: no levels in the IDE** (rule 2). What a beginner does not use is out of
  sight, not switched off.
- **Should the editor tidy code unasked?** Wirth calls editor wizards that capitalize words unasked "a bad
  idea". QuickBASIC's editor did it, and its users expect it. **Chosen, by the user: tidying each line
  is off by default, and one setting turns it on** (question 6).
- **Is a setting a feature?** Knuth of C++: when the designers "had two competing ideas … they said 'OK,
  we'll do them both'". **Chosen: few settings.** A setting is added when people are seen to want opposite
  behaviors, not to avoid a decision.

## 5. What it looks like

The nine screens of `01-mockups\index.html` show this section. In short:

```
+---------------------------------------------------------------------------+
| File  Edit  Search  View  Run  Debug  Tools  Help                         |  the menu bar: every command
| [ Run F5 ] [ Step F10 ] [ Test ]  New  Open  Save   Examples  Help F1      |  the toolbar: the daily ones
+-----------+-------------------------------------------+-------------------+
|  LEFT     |  tabs, when there is a second file        |  RIGHT            |
|  Files    |                                           |  Help             |
|  SUBs     |            the code                       |  Examples         |
|           |                                           |  Variables, Watch |
| to move   +-------------------------------------------+  to read beside   |
| around    |  BOTTOM: Problems, Output, Find results,  |  the code         |
|           |  Tests: lists that point into the code    |                   |
+-----------+-------------------------------------------+-------------------+
|  OK, or the first error                                  Line 3, Col 5    |  the status line
+---------------------------------------------------------------------------+
```

- **Always there:** the menu bar, the toolbar, the code and the status line. That is the first start
  (mockup 1), and it is QBasic's screen with a toolbar.
- **Three panels, each with one job** (rule 7). Left: moving around the program (Files, SUBs). Right: what
  is read beside the code (Help, Examples, and Variables and Watch while stepping). Bottom: lists, the
  program's output and input (Problems, Output, Find results, Tests, and the Immediate tab while debugging). A panel is closed until something opens it,
  remembers its size, and closes with its ✕ or Esc.
- **The menu bar is where everything lives**, as in QBasic and QB64pe, with each key written beside its
  command. The toolbar repeats only the daily ones, with a word on each button. A command list on a key
  finds any command or file by typing (mockup 6); it is a second way in, never the only one.
- **The keys are today's common ones** (§2): F5 run with the debugger and continue, Ctrl+F5 run without
  it, F10 step over, F11 step into, Shift+F11 step out, Shift+F5 stop, F9 breakpoint, F12 go to definition,
  F2 rename, F1 help. Those beyond F5 and Ctrl+F5 are Visual Studio's and VS Code's from memory, to be
  checked when step 3 is designed. QB64pe's keys are a key set to choose: F2 the SUBs list, F8 step over,
  F7 step into, F6 step out (`..\QB64pe\source\ide\ide_methods.bas`, lines 247 to 345 and 6348 to 6378).
- **Where the program runs:** in its own window, as today. It is the real program, with its real size, keys
  and sound. A program that writes to a console shows its text in Output.
- **A program of several files.** Run always runs the program, whichever file is in front. The toolbar
  names the program when the folder holds more than one.
- **Settings are two forms** (mockup 7). The program's is a form over `qb64rust.toml`, the file the
  compiler, the formatter and VS Code already read. The IDE's own is short: theme, font, tidying, keys.
- **The look.** Light, dark, and a classic blue theme for those who want QBasic's screen. Windows' own
  setting chooses between light and dark at first.

## 5a. What other BASIC IDEs do, and where the draft followed QuickBASIC too closely

Added on 2026-12-21, after the user asked whether the design holds too strictly to the old QuickBASIC IDE,
and whether other BASIC IDEs had been looked at. Until then only FBIde, VisualFBEditor and Small Basic
had been (study 72). These were read on 2026-12-21 through a web search's extracts, not in full; none was
installed or run. §13 has the pages.

| IDE | What it has that the draft lacked or placed late |
|---|---|
| **Visual Basic 6** (Microsoft, 1998) | The **Immediate window**: type a statement or an expression while the program is paused and see the result. **Editing the code while paused**, then "Set Next Statement" to run a line again. A Project Explorer and an Object Browser for what a library holds |
| **Visual Studio, for Visual Basic .NET** | **"Pretty listing"**: it reformats each line, fixes the case of keywords and names, and closes a string's quote. It **adds the closing line** of a block: `End Sub` after a `Sub` line, `Next` after `For`. Syntax tips while typing a statement. **Code snippets** to insert |
| **Xojo** | One workspace: a Navigator on the left, the editor in the middle, a **Library and an Inspector on the right** for the form designer, and Find, Errors and Messages at the bottom. Running an app **switches the window to the debugger**. "Break On Exceptions". A **profiler** that lists each method called with its time. More than one workspace window, for two screens |
| **PureBasic** | A procedure browser that also lists **comment marks**. An **issue browser** for `TODO`-style comments, by priority. **Templates** of code. A **profiler that counts how often each line ran**. A form designer. The debugger also as a program of its own |
| **Gambas** | A form editor with a menu editor and an icon editor. A debugger and a **profiler**. **Git support** since 3.11. A debugging panel that can be moved to another screen |
| **twinBASIC** | A **Debug Console** that works like the Immediate window, with completion. Many panels (Project Explorer, Outline, History, Call Stack, Variables, Watches, Problems) and layouts that can be saved |
| **B4X** (B4A, B4J) | **Hot code swap**: change the code while the program runs, save, and the running program is updated. Warnings shown as typed. Since March 2026, a tool that packs a project into one file for an AI assistant |
| **WinFBE** (FreeBASIC) | An all-in-one package of editor, visual designer and compilers. A function list. Archived by its author in August 2025 |

**Where the draft followed QuickBASIC and QB64pe too closely.** Each is Claude's judgment.

1. **The keys.** The draft made QB64pe's the default. F8 for step over, F7 for step into and F6 for step
   out are QB64pe's alone, and the draft gave F8 and F12 two jobs each. Most people who have used any
   debugger know F10 for step over and F11 for step into. That these are Visual Studio's and VS Code's keys
   is from memory, not checked. **Decided: today's common keys by default** (user, 2026-12-21:
   "default keys should be today's common ones"). QB64pe's are a key set to choose.
2. **Run and Step as two things.** In QB64pe a program is run, or it is started paused. How the others
   handle F5:

   | IDE | F5, or its Run key | Running without the debugger |
   |---|---|---|
   | Visual Studio | F5 is "Start Debugging": it runs to the first breakpoint | Ctrl+F5, "Start Without Debugging": breakpoints are not hit |
   | Xojo | Run (Ctrl+R) starts the app in debug mode; the same key resumes a paused app | Only by building the app. Build is a separate command |
   | Visual Basic 6 | F5 is Start. Ctrl+Break pauses the running program at any time | None: a program started in the IDE can always be paused |
   | PureBasic | F5 is "Compile/Run", with the debugger on or off as the program's saved setting says | "Compile without Debugger" in the Compiler menu, for one run |
   | QB64pe | F5 is Start, with no debugger | F5 is that. F7 or F8 starts paused, in a `$DEBUG` build |

   So F5 can stop at a breakpoint in four of the five, and Visual Studio and PureBasic keep a second
   command for a run without the debugger. Gambas and Thonny were not checked.
   **Decided: F5 runs with the debugger, and stops at a breakpoint or a runtime error. Ctrl+F5 runs
   without it** (user, 2026-12-21: "yes, F5 with debugger, Ctrl+F5 without"). The window changes only when the program actually pauses, so a run with no breakpoints
   looks as it does today. What a debug build costs in build time and speed was not measured. If it is
   much slower, F5 uses the debug build only while breakpoints are set.
3. **A debugger that only watches.** QuickBASIC, Visual Basic 6, twinBASIC and VBA all let the user type a
   statement at a paused program. The draft had variables, watch and the call stack, and no Immediate
   window. It is the feature closest to BASIC's own idea of a conversation with the computer (Kemeny and
   Kurtz's rule 4). **Decided: an Immediate tab in the bottom panel, built with the debugger, over an
   evaluator of BASIC of QB64Rust's own in `qb64rust dap`** (user, 2026-12-21: "Yes"). The evaluator
   parses the line with QB64Rust's parser, reads and writes variables through `lldb`, and computes the
   value itself, as Delve does for Go. Calling the program's own SUBs and FUNCTIONs from it comes later.
   *Instead of* translating the line to C++ for `lldb`'s compiler, which depends on `lldb` handling
   libqb's types.
4. **Help as the old IDE's pages.** The draft's help is a reference and a tutorial. The others also help
   while typing: closing lines added, snippets, syntax tips. **Proposed: add the closing line of a block,
   and snippets, in step 1.**
5. **A profiler as a later study.** Three of these IDEs ship one, and PureBasic's is a count of how often
   each line ran. QB64Rust already has that count: `qb64rust --coverage`. **Proposed: line counts in the
   margin in step 6.** A report of time per SUB still needs work in QB64Rust.
6. **The form designer as an afterthought.** Every BASIC IDE after QuickBASIC is built around one: Visual
   Basic, Xojo, Gambas, PureBasic, WinFBE, VisualFBEditor. It still needs its forms runtime first
   (`..\basic-renaissance\09-form-builder.md`). **Proposed: it stays later, but the window is laid out for
   it now**: the designer is a tab in the middle, its toolbox and its properties go in the right panel, as
   in Xojo.

**What was kept from QuickBASIC on purpose, and why it may stay:** the empty editor at the start; a menu
bar, which Visual Basic, Visual Studio, Xojo, PureBasic and Gambas all still have; "OK" in the status line;
tidying each line, which Visual Studio still does for Visual Basic; the SUBs list, which PureBasic and
WinFBE have as a panel; and the classic blue theme, as an option only.

**Not taken from the others:** panels that can be dragged anywhere and layouts to save, as in twinBASIC.
Rule 7 keeps three panels with one job each. A second window for a second screen is worth having.

## 6. The whole feature list

Mockup 9 shows this list as the IDE's menus. "Have" says what QB64Rust already supplies, so that the IDE's
part is a window over it. The step is §8's.

| Area | Features | Have | Step |
|---|---|---|---|
| **Editing** | Undo, find and replace, folding, several cursors | The editor component | Built |
| | Colors, errors as typed, completion, hover, go to definition | `qb64rust lsp` | Built, colors by a stand-in |
| | Rename, find all uses, the parameter hint, quick fixes, format | `qb64rust lsp`, the formatter | Built |
| | Tidy each line (off by default), comment and uncomment | The formatter | Built |
| | The closing line of a block added (`END SUB`, `NEXT`), and code snippets (§5a) | `textDocument/onTypeFormatting`, `qb64rust/snippets` | Built |
| | Expand the selection to the enclosing block (`IF … END IF`, `SUB … END SUB`) on one key, and shrink it back (§6a) | `textDocument/selectionRange`, which `qb64rust lsp` does not answer yet | 1 |
| | Tabs, go back and forward, go to line | | Built |
| | Code page 437 and UTF-8 files, and converting between them | `qb64rust/documentEncoding`, `qb64rust/declaredEncoding` | Built |
| | Split editor, bookmarks | | 4, 6 |
| **Moving around** | The SUBs list of the whole program | `workspace/symbol` | Built |
| | The folder's files, recent programs, find in files, the command list | | 4 (recent: built) |
| **Running** | Run, build only, check without building, the command line, the Output panel | `qb64rust` | Run built; the rest 1 |
| | A scratch program: code that runs without being saved as a file or a project (§6a) | `qb64rust` on a temporary file | 1 |
| | Run in the browser | `qb64rust --target wasm`, `qb64rust serve` | 4 |
| | How often each line ran, shown in the margin (§5a) | `qb64rust --coverage` | 6 |
| | A report of the time per SUB (Knuth's request of every compiler) | Not built in QB64Rust | Later |
| **Debugging** | Start paused, step over, into and out, run to the cursor, breakpoints, variables, watch, the call stack, change a value, stop where a runtime error happens | `qb64rust dap` | 3 |
| | The Immediate tab: a statement or an expression typed at a paused program (§5a) | Watch takes names only; an evaluator of BASIC expressions is a row of QB64Rust's `someday\tools.md` | 3, after the evaluator |
| | Changing the code of a running program (§5a) | Not built. A program is compiled through C++, so this needs a study | Later |
| **Testing** | The list of tests, run all or one, the failed line, step through a test | `qb64rust test` | 5 |
| **Help and learning** | The word's page beside the code | The reference's pages | Built |
| | Where each word comes from, in hover and completion: QuickBASIC 4.5, QB64pe or QB64Rust (§6a) | Not recorded per word. QB64's words start with `_`, and QB64Rust's own are behind `$EXTENSIONS` | 1 |
| | Contents, index and search of the whole reference; the tutorial; the cookbook; the topic guides | `..\QB64Rust\docs\reference`, `docs\guide` | 1 |
| | Examples to open; "Run this example" and "Put it in my program" on a help page | The reference's examples with recorded output | 1 |
| **Projects** | New project, the program's settings as a form, choose the program, clean the build files | `qb64rust init`, `qb64rust.toml` | 4 |
| **The IDE's own** | Theme, font size, key sets and changing a key, the session restored at the next start | | 1 (keys: 4) |
| | Work is never lost: closing never asks to save, and unsaved changes come back at the next start (§6a) | | Built |
| | A local history: each saved version of each file, kept by the IDE without Git, to compare and restore (§6a) | | Built |
| **Small tools** | The ASCII chart and key codes, the color mixer, a calculator for BASIC expressions, hearing a `PLAY` string and seeing a `DRAW` string, line-number tools, export as HTML, print, the generated C++, converting a QuickBASIC 4.5 binary file | QB64pe's IDE has the first four. `qb64rust --dump cpp` | 6 |
| **Changes** | What changed since the last save and the last commit, commit, the history of a file | Git, if it is installed. Not designed | 7 |
| **Getting it** | One installer with the compiler and its C++ toolchain inside; a check for a new version | QB64Rust's release files | 2 |
| | A health check: the compiler found, the C++ toolchain present, the server running, the help in place, and for each failure what to do (§6a) | `qb64rust toolchain` | 2 |
| **Later, from the survey** (§6a) | Prefixes in the command list (`@` a SUB, `:` a line). Each variable's value shown after the line that used it, at a stop. Release notes shown after an update. Sharing a program in one step, as an `.exe` or a web page. A plotter of the numbers a program prints. A spelling check of comments and strings only. A list of the keys that can follow the first key of a chord. Tests rerun on save, with coverage in the margin. A board of builds and test runs by state. A list in `README.md` of what does not work yet | | Later, each placed when its step is planned |
| **Later, each with a study first** | The form designer (`..\basic-renaissance\09-form-builder.md`). Libraries and packages (QB64Rust's `studies\50`). An assistant. Add-ins (`02-extensions.md`, a draft). Translations of the IDE's own text | | Later |

**Not in the list, and why:** a terminal. Run, Step, Test and the Output panel are what a terminal would be
used for here. It can be added when someone is seen to need it (rule 9). The user's answer to question 4
left it out for now; it is in `docs\TODO.md`.

## 6a. What the survey of 62 IDEs added

`..\basic-renaissance\25-ide-survey\` looks at 62 IDEs and editors, one file each, with an analysis in its
`README.md`. On 2026-12-21 the user took its panel's six picks into §6 (§2):

| Feature | Seen in (the survey's file) | Why now |
|---|---|---|
| Closing never asks to save, and unsaved changes come back | Sublime Text (`56`), Notepad++ (`42`) | Losing work drives a newcomer away; nothing is needed from QB64Rust |
| A local history of each file, without Git | JetBrains (`01`), Passenger (`19`), ecode (`40`) | The same; it is the "without Git" half of question 7 |
| A health check of the toolchain | Neovim's `:checkhealth` (`41`) | A failed setup is the other thing that drives newcomers away; it belongs with the installer |
| Expand the selection to the enclosing block | Ki (`39`), Helix (`37`), VS Code, JetBrains | Cheap once the server answers `selectionRange`, and BASIC's blocks are long |
| A scratch program | FBIde's quick-run (`26`), GNOME Builder's drafts (`46`), Xcode's `#Playground` (`57`) | The first thing a newcomer or a class does |
| Where each word comes from | Android Code Studio's "since" and "deprecated" (`24`) | Shows a QB64pe user what is QB64Rust's own |

The survey's other ten ideas are in §6's "Later, from the survey" row. Its section 7 discusses, for later, a
form designer, AI agents, an IDE in the browser and a live session beside the editor; section 6 lists what
to avoid.

## 7. What it is today

The prototype of 2026-12-21, built as the OpenSpec change `prototype-window`, and five changes of step 1,
`window-frame`, `installer-trial`, `files-and-session`, `code-tools` and `typing-aids`. `README.md` lists what it does; the specs are in `openspec\specs\`.

- **Built:** the rows marked "Built" in §6. A menu bar (File, Edit, Search, View, Run, Help) and a toolbar of
  five buttons. The three panels of §5: SUBs on the left; Help and History as tabs on the right; Problems, Output and
  Find Results as tabs at the bottom. Save As, Save All, Exit, and Ctrl+F5.
- **Measured on Windows:** the exe is 28.4 MiB. The window appears in about 350 ms. Typing at the end of a
  5,085-line program is no slower than in a one-line program. With 20 files of 2,000 lines open at the last
  close, a debug build answers its first command 0.7 s after the start, against 0.4 to 0.5 s with one file
  (2026-12-23).
- **Size:** 13,027 lines of Rust in 27 files, tests included (2026-12-23).
- **A stand-in, against rule 8:** the colors come from a keyword list of ours in `src\highlight.rs`, because
  the server does not answer `textDocument/semanticTokens` yet.
- **Tests:** 258, of which 162 drive the whole window headless (`src\window_tests.rs`, `src\files_tests.rs`,
  `src\tools_tests.rs` and `src\typing_tests.rs`), with no `qb64rust` and no file dialog, and one draws it to a picture through wgpu
  (`src\screenshot_tests.rs`). The real server and the file dialogs are still checked by hand.
- **A rough installer, measured** (the change `installer-trial`, 2026-12-21; `installer\README.md`). Inno
  Setup 7 builds it, for one user and with no administrator prompt, into `%LOCALAPPDATA%\Programs\QB64RustIDE`,
  with QB64Rust 0.9.0's release zip unchanged inside. With the toolchain's zip inside (version A) it is 194.7 MB;
  with the toolchain's files compressed with the rest (version B) it is 90.7 MB. In Windows Sandbox, with no
  network, B installed in 66 to 69 s and A in 34 s; the first build took about 30 s and the next one about 1 s;
  B uses 548 MB of disk. The IDE's window opened in 2 to 3 s. B is the one kept (`docs\DECISIONS.md`,
  2026-12-22).

## 8. The order to build it

Each step is an OpenSpec change in this repo, or several. Each ends in an IDE that is whole at its size
(rule 9). The efforts are estimates in Claude's time, not measurements.

| | Step | What it holds | Effort |
|---|---|---|---|
| 1 | **The everyday window** | The menu bar and the three panels. Tabs. The SUBs list. Rename, find all uses, the parameter hint, quick fixes, format and tidying. Code page 437. Output. Help's contents, index and search; the tutorial; examples that run. Themes, font size, the session. Tests of the window, written first. From §6a: work never lost, the local history, expanding the selection, the scratch program, where each word comes from | About eight sessions, and about two more for §6a's five |
| 2 | **The Windows installer** | One file with the IDE, `qb64rust`, its C++ toolchain, the reference, the guide and the examples, built by Inno Setup 7 from the trial's script (`installer\`). The health check (§6a). A Start menu entry. `.bas` files open in it if the user agrees. A first release on GitHub | About three sessions, and a check on a clean Windows (`installer\sandbox\`) |
| 3 | **The debugger** | Everything in §6's Debugging row, over `qb64rust dap` | About five sessions |
| 4 | **Projects** | The Files panel, find in files, the command list, the program's settings form, New project, run in the browser, key sets, split editor | About six sessions |
| 5 | **Tests** | The Tests panel over `qb64rust test`, and stepping through a test | About two sessions |
| 6 | **The small tools** | §6's Small tools row | About four sessions |
| 7 | **Changes** | A design first: what the IDE shows of Git, and what it does when Git is not installed | Not estimated |
| 8 | **Linux, then macOS** | The server and a build tried on Linux, then its package. macOS after | Not estimated |

A rough installer is built at the start of step 1, to measure its size and find its problems early (§10).
After step 5 we try the day's work of §3.

**Step 1 is eight OpenSpec changes, in this order** (agreed by the user on 2026-12-21; the design of
`window-frame`, D1; the fourth split in two on 2026-12-23):

| | Change | What it holds (§6's rows) |
|---|---|---|
| 1 | `window-frame` | The window's tests, the menu bar, the three panels, Problems and Output, Save As, Exit. Done |
| 2 | `installer-trial` | A rough installer, to measure its size and its time to install in Windows Sandbox. Done |
| 3 | `files-and-session` | Tabs, go back and forward, go to line, recent programs, the session restored, work never lost, the local history, code page 437 and converting. Done |
| 4 | `code-tools` | What rests on the language server: the SUBs list in the left panel, rename, find all uses, the parameter hint, quick fixes, format. Done |
| 5 | `typing-aids` | Tidying each line, comment and uncomment, the closing line of a block, snippets. Done |
| 6 | `run-commands` | Build only, check without building, the command line, the program's console output and input in the Output tab, the scratch program |
| 7 | `help-and-learning` | The reference's contents, index and search, the tutorial, the cookbook, the topic guides, examples that run and go into the program, where each word comes from |
| 8 | `look-and-settings` | The light, dark and classic blue themes, font size, the IDE's own settings, expanding the selection |

Changes 7 and 8 need answers from QB64Rust first (§9). The stand-in colors go when QB64Rust answers
`textDocument/semanticTokens`.

**What stays after the writing:** the user's time to look at each screen, likely twice; a build and a test
run of the IDE at each release; gpui and `gpui-component` to keep current, while gpui is still before 1.0;
and signing. An unsigned installer gets a warning from Windows SmartScreen. A certificate costs money each
year and is the user's to buy; the price was not checked.

**The version.** The IDE has its own version, 0.x. Each release names the QB64Rust version inside it.

## 9. What QB64Rust supplies

The IDE asks; QB64Rust answers (rule 8). Each of these is work in QB64Rust, recorded there in
`docs\studies\73-ide.md`:

- `textDocument/semanticTokens`, so that `src\highlight.rs` can go.
- The examples, the tutorial and the cookbook as lists with titles and topics, to ship in the installer.
- Messages in plain words for the commonest mistakes.
- A release that the installer can take the compiler and the toolchain from.
- A report of where a program's time goes.
- `textDocument/selectionRange`, for expanding the selection to the enclosing block (§6a).
- An evaluator of BASIC expressions and assignments in `qb64rust dap`, for the Immediate tab and Watch
  (§5a item 3), before step 3 ends.
- Where each word comes from (QuickBASIC 4.5, QB64pe or QB64Rust), for hover and completion (§6a).
- The results of `qb64rust test` as they happen, for the Tests panel. `--format json` exists; whether it
  reports each test as it ends was not checked.

## 10. The panel

The six standing roles, and three more, as in study 72: a **user-experience designer** and a **teacher of
beginners**, because the question is how it feels, and a **desktop application engineer**, because an
installer decides whether anyone gets that far.

- **User-experience designer:** "full-featured" and "simple" meet in rule 1, and it only works if the
  three panels keep their one job each. The moment Help may also appear at the bottom, or Problems on the
  right, the window needs a layout manager and a manual. A menu bar is right for a full IDE: it is the one
  place a person can read everything the program can do.
- **Teacher:** I withdraw nothing about the first hour: the empty editor, one Run button and help beside
  the code are what a beginner meets, and the rest being one menu away does them no harm. What harms a
  beginner is a first screen that asks questions. Keep rule 2: a "beginner mode" would teach a second IDE.
- **QB64 engineer:** this is the IDE QB64 users have asked for since the old one: the same keys and menus,
  with a real debugger and a SUBs list across files. Code page 437 and many `$INCLUDE` files belong in
  step 1. The classic blue theme costs little and will be the first thing they look for.
- **Pragmatic engineer:** the list of §6 is about 28 sessions before Git and the other systems. The order
  matters more than the total: after steps 1 and 2 it can be given to people, and after step 3 it does
  what the purpose of 2026-10-26 names. Do not start step 7 without its design.
- **Compiler and languages engineer:** rule 8 is what makes a full IDE affordable beside the extension.
  Nearly every row of §6 has something in the "Have" column. The stand-in highlighter is the one debt
  against the rule; pay it in step 1.
- **Rust engineer:** the unknowns are in the editor library, not in our code: tabs, a rename box, the
  parameter hint, a split view, a menu bar. Step 1 starts by finding out which exist in `gpui-component`
  and which we draw ourselves. Stay on released versions of gpui and the library.
- **Test engineer:** the window has no tests, and step 1 triples its features. Build the window's test
  first, on the library's driver that this repo's README describes, and let each feature add its case.
  The driver cannot reach the system's file dialogs, so Open and Save keep a model tested without them.
- **Desktop application engineer:** build a rough installer at the start of step 1. The toolchain is a
  190 MB download today, so the installer's size and its time to install are the first things a person
  meets. Test it in Windows Sandbox, which starts clean each time.

**The panel's recommendation:** the list of §6 and the order of §8. It is split on one point, the order of
steps 2 and 3, which is question 5.

## 11. Questions for the user

1. Answered on 2026-12-21: §6 is the whole list.
2. Answered on 2026-12-21: the nine rules stand, with rule 1 reworded. A welcome page (against rule 3) and
   modes (against rule 2) are in `docs\TODO.md` for later.
3. Answered on 2026-12-21: the layout of §5 is right.
4. Answered on 2026-12-21: no terminal for now; it is in `docs\TODO.md`.
5. Answered on 2026-12-21: the installer comes before the debugger, as §8 orders them.
6. Answered on 2026-12-21: tidying each line is off by default, with a setting to turn it on.
7. Answered on 2026-12-21: yes, the IDE supports Git, after a design of its own (step 7). A file's own history
   without Git, as QB64pe's "Undo/History" has, was answered on 2026-12-21: the local history of §6a, in
   step 1.
8. Answered on 2026-12-21: today's common keys are the default (§2, §5a item 1).
9. Answered on 2026-12-21: F5 runs with the debugger, and Ctrl+F5 without (§2, §5a item 2). What a debug
   build costs is still to be measured, in step 3.
10. Answered on 2026-12-21: the Immediate tab is built with the debugger, over an evaluator of BASIC of
    our own (§5a item 3), and the bottom panel holds lists, output and input (§5).
11. Answered on 2026-12-21: dropped. Watching a newcomer try it is not part of the development.
12. Answered on 2026-12-21: the IDE is called "QB64Rust IDE", for now.

## 12. Not checked

- Nobody has done a day's work in the prototype. §3 and §5 are a reading of
  the tutorial, QB64pe's menus, the two older studies and the sources they cite.
- The quotations of §4 are from the two `basic-renaissance` notes named there, which give each one's
  source; none was looked up anew.
- The IDEs of §5a were read through a web search's extracts on 2026-12-21, not in full, and none was
  installed or run. Not found in those extracts: Visual Basic 6's editor options, Visual Studio's Hot
  Reload for Visual Basic, whether PureBasic still has its variable viewer and color picker, whether
  Gambas has an immediate console, and Xojo's remote debugging and "Analyze Project".
- That F10 and F11 are Visual Studio's and VS Code's keys for step over and step into. From memory.
- What a debug build costs against a plain one, in build time and in the program's speed.
- Whether `qb64rust --coverage` gives counts per line in a form the IDE can read as they are.
- Whether `gpui-component` has a menu bar, tabs, a split view, a rename box and a parameter hint.
- Whether a debug session over `qb64rust dap` can be driven from gpui. Nothing was tried.
- What Windows SmartScreen shows for a downloaded copy of the installer, and an install by a user who is not an
  administrator (Windows Sandbox's user is one). Why one of three sandbox runs of version B stalled in its first
  build (`installer\README.md`).
- A build by a real Windows user whose profile path has a space. The install folder, the untitled programs and
  Documents are all under the profile, and QB64Rust 0.9.0 fails on a space in its own path and in the program's
  folder. Both are fixed in QB64Rust since 2026-12-22, and builds under a folder `C:\Users\Jane Doe` passed in
  Windows Sandbox with that compiler. Step 2 needs a release with both fixes (`installer\README.md`).
- Run pressed in an installed IDE. The sandbox runs start the compiler themselves (`installer\README.md`).
- How long a build takes after the first one, as the user of the IDE sees it.
- QB64pe's key for help.
- The server and a build on Linux. macOS at all.
- The price of a code signing certificate.

## 13. Sources

- `..\basic-renaissance\25-ide-survey\`: 62 IDEs and editors, one file each, and the analysis in its
  `README.md` (§6a).
- QB64Rust's study 72, "An IDE of our own": `..\QB64Rust\docs\studies\archive\72-own-ide.md`. The ways to
  build an IDE, what FBIde and VisualFBEditor teach, the prototype's four answers, and its list of sources.
- QB64Rust's study 55, "Making the editor feel like BASIC":
  `..\QB64Rust\docs\studies\55-editor-experience.md`. What is hard in VS Code, and the panel's mockups.
- `..\basic-renaissance\04-kemeny-and-kurtz-after-1964.md`: the eight design rules of *Back to BASIC*
  (1985), Kurtz's memo of 1963, and the six requirements.
- `..\basic-renaissance\05-voices-for-simplicity.md`: Hoare (1973), Dijkstra (1972), Wirth (1974, 1995 and
  later), Knuth, Brooks (1986), the Zen of Python, Hunt and Thomas, Hickey (2011), Pike (2015), Czaplicki
  (2015), Hejlsberg (2026), Hedy (2020), Gleam, Steele (1998), and the section "The evidence against".
- QB64pe's IDE menus: `..\QB64pe\source\ide\ide_methods.bas`, lines 247 to 345 and 6348 to 6378.
- Visual Basic 6: <https://learn.microsoft.com/en-us/previous-versions/visualstudio/visual-basic-6/aa242109(v=vs.60)>
  (the IDE's elements),
  <https://learn.microsoft.com/en-us/previous-versions/visualstudio/visual-studio-6.0/aa238760(v=vs.60)>
  (the Immediate window), <https://learn.microsoft.com/en-us/office/vba/language/reference/user-interface-help/debug-menu>
  (Set Next Statement, in VBA's editor)
- Visual Studio for Visual Basic: <https://learn.microsoft.com/en-us/visualstudio/ide/reference/options-text-editor-basic-visual-basic>,
  <https://learn.microsoft.com/en-us/previous-versions/visualstudio/visual-studio-2013/18yz4be4(v=vs.120)> (snippets)
- Xojo: <https://documentation.xojo.com/getting_started/using_the_ide/introduction.html>,
  <https://documentation.xojo.com/getting_started/using_the_ide/navigator.html>,
  <https://documentation.xojo.com/versions/2022r2/getting_started/debugging/debugger_usage.html>
- PureBasic: <https://www.purebasic.com/documentation/reference/ide_tools.html>,
  <https://www.purebasic.com/documentation/reference/ide_debugtools.html>,
  <https://www.purebasic.com/documentation/reference/ide_debugger.html>
- Gambas: <https://gambaswiki.org/edit/doc/whatisgambas>, <https://gambaswiki.org/edit/doc/release/3.11.0>,
  <https://www.linuxlinks.com/gambas>
- twinBASIC: <https://nolongerset.com/debugging-code-in-twinbasic/>,
  <https://nolongerset.com/twinbasic-update-january-28-2024/>. A user's reports, not the project's documents.
- B4X: <https://www.b4x.com/guides/B4XIDE.html>, <https://b4x.com/android/forum/threads/rapid-debugger.33120/post-194331>,
  <https://b4x.com/android/forum/threads/b4j-v10-5-beta-with-integrated-code-bundle-tool-has-been-released.170433/page-2>
- WinFBE: <https://github.com/PaulSquires/WinFBE>
- What F5 does: <https://learn.microsoft.com/en-us/visualstudio/debugger/debugger-feature-tour> and
  <https://learn.microsoft.com/en-us/archive/blogs/zainnab/start-debugging-vs-start-without-debugging>
  (Visual Studio), <https://documentation.xojo.com/getting_started/using_the_ide/running_the_project.html>
  (Xojo), <https://learn.microsoft.com/en-us/previous-versions/visualstudio/visual-basic-6/aa231224(v=vs.60)>
  (Visual Basic 6), <https://www.purebasic.com/documentation/reference/ide_compiler.html> (PureBasic)
- QB64Rust's manual, for `qb64rust test` and `qb64rust.toml`: `..\QB64Rust\docs\MANUAL.md`.
- The tutorial: `..\QB64Rust\docs\guide\tutorial\`.
