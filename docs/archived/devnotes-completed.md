# Development notes: completed

What is finished, kept for what it found. One section for each document or part of one.

## The installer's trial

From `installer\README.md`, moved on 2026-12-27, when the installer of 0.1.0 had been measured. The trial's change is
`openspec\changes\archive\2026-12-22-installer-trial\`.

### Measured

On 2026-12-21, on the development machine (8 cores, Windows 11 Pro 26300):

- **Windows Sandbox works with its network off.** The probe's logon command ran 37 s after the sandbox was
  started, and the sandbox had shut down at 58 s. `ISCC.exe` was compressing version B beside it. Later runs
  reached the logon command in 15 to 25 s.

What goes in (`target\installer\build.json`):

| Part | Size |
|---|---|
| `qb64rust-ide.exe`, release, C runtime linked in | 30.96 MB |
| The compiler's folder (`qb64rust.exe`, libqb, notices, `MANUAL.md`) | 37.8 MB, from a 9.96 MB zip |
| The reference's 417 pages | 1.04 MB |
| llvm-mingw | 190.7 MB zipped, 471.6 MB unpacked |

The installers:

| | A, the zip | B, unpacked |
|---|---|---|
| Installer | **194.7 MB** | **90.7 MB** |
| `ISCC.exe`, `lzma2/max` | 49 s | 174 s |

LZMA2 over the whole unpacked toolchain takes it to well under half of llvm-mingw's own zip, which compresses each
file alone.

In Windows Sandbox, with no network:

| | A (one run) | B (second and third runs) |
|---|---|---|
| Install, silent | 34 s | 69 s and 66 s |
| Install mode | "Administrative install mode: No" | the same |
| Where | `%LOCALAPPDATA%\Programs\QB64RustIDE`, uninstall entry under `HKCU` | the same |
| Disk after the first build | 74.8 MB in the IDE's folder, and 471.6 MB in `%LOCALAPPDATA%\qb64rust\toolchain` | 548.2 MB, all in the IDE's folder |
| First build of `hello.bas` (libqb's objects built) | 31.2 s | 29.4 s and 30.7 s |
| Second build | 1.6 s | 0.9 s and 0.9 s |
| The program | printed "Hello, world!" | the same |
| The IDE from the Start menu | window in 3.1 s, titled "Untitled - QB64Rust IDE", Run enabled, the language server running | window in 2.0 s, the rest the same |
| Uninstall | 3.2 s. The IDE's folder, the Start menu entry and the uninstall entry are gone, and `hello.bas` stays. The shared toolchain stays (471.6 MB) | 4.1 s and 5.2 s. Nothing is left |

**B's first run stalled.** It installed, then its first build printed only "building …" and had not ended when
the run's limit closed the sandbox, 30 minutes later. Its second and third runs, and a build on the host with the
same toolchain given the same way (35.1 s, against 33.1 s for A's way), all passed. The cause is not known. That
run started the compiler with PowerShell's `*>` redirection; the later runs start it with `Start-Process` and a
limit of 300 s per build, which records the processes still running if it is reached. The build on the host the
night before, with the same toolchain, also had gaps of hours between libqb's objects, but the machine may have
slept then.

What the trial found:

- **The IDE needed `VCRUNTIME140.dll`**, which the sandbox does not have: Windows said "The code execution cannot
  proceed because VCRUNTIME140.dll was not found". The IDE now links the C runtime statically
  (`.cargo\config.toml`), as QB64Rust does, and imports only Windows' own DLLs. So the sandbox does stand in for a
  clean Windows here.
- **QB64Rust 0.9.0's compiler fails every build when its own path has a space.** In `QB64Rust IDE` clang reported
  `no such file or directory: 'IDE/qb64rust/libqb/internal/c'`. The installer now uses `QB64RustIDE`, and QB64Rust
  quotes the path since 2026-12-21. 0.9.0 also fails on a program in a folder with a space, which QB64Rust fixed
  on 2026-12-22 (its commit `d608b096`). No release has either fix yet.
- **So with 0.9.0, a user whose Windows profile path has a space, such as `C:\Users\Jane Doe`, cannot build at
  all.** Every folder the IDE uses is under the profile: the install folder in `%LOCALAPPDATA%\Programs`, the
  untitled programs in `%TEMP%`, and Documents. Step 2's installer must carry a QB64Rust release with both fixes.
- **With both fixes, those folders work.** On 2026-12-22 an installer with a compiler built from `d608b096` ran in
  Windows Sandbox. It was installed under a folder `C:\Users\Jane Doe` made for the test, with `%TEMP%` there too.
  A program in `Documents\my game` and one in the temporary folder both built and ran. The sandbox's user was not
  a real account of that name.
- **An install over an older version works.** In the same run, that installer went over version B with 0.9.0, which
  had built a program. The compiler was the new one, the old libqb objects and a file added to `toolchain\` were
  gone, and the next builds passed (44 s, then 0.8 s). The uninstall left nothing but the user's program.
- **The IDE's window draws in the sandbox**, which has no GPU of its own.
- **The window is taller than a small screen.** The sandbox's screen is 1214 by 651 pixels, and the status line
  falls below its bottom edge (`screen.png` of each run). The window's first size should
  fit the screen it opens on.
- **Not checked by the trial:** SmartScreen, since a file copied into the sandbox has no mark of the web; a user
  who is not an administrator, since the sandbox's user is one (the install log's "Administrative install mode:
  No" shows that no elevation was asked for); the IDE's own Run, which is not driven (the builds use the same
  command it runs).

### Checked against the spec `installer`

| Requirement | Result |
|---|---|
| For one user, with no administrator prompt | Passed as far as the sandbox shows: non-administrative install mode, `HKCU`, a folder under the profile. The first build wrote `libqb\build` with no access error |
| With no network | Passed: the sandbox had its network off, and `hello.bas` built and ran |
| A Start menu entry starts the IDE | Passed: "QB64Rust IDE" opened the window with Run enabled |
| An uninstall removes what the install and the builds put there | Passed for B. For A, the shared toolchain stays by design (design D3), and everything else goes |

## What other BASIC IDEs do

From `docs\studies\01-the-ide.md` §5a, §12 and §13, moved on 2026-12-29. What came of it is in §5a there, under the same
numbers.

The user had asked whether the design holds too strictly to the old QuickBASIC IDE, and whether other BASIC IDEs had
been looked at. Until then only FBIde, VisualFBEditor and Small Basic had been (QB64Rust's study 72). These were read on
2026-12-21 through a web search's extracts, not in full; none was installed or run.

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

### Where the draft followed QuickBASIC and QB64pe too closely

Each is Claude's judgment.

1. **The keys.** The draft made QB64pe's the default. F8 for step over, F7 for step into and F6 for step
   out are QB64pe's alone, and the draft gave F8 and F12 two jobs each. Most people who have used any
   debugger know F10 for step over and F11 for step into.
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
3. **A debugger that only watches.** QuickBASIC, Visual Basic 6, twinBASIC and VBA all let the user type a
   statement at a paused program. The draft had variables, watch and the call stack, and no Immediate
   window. It is the feature closest to BASIC's own idea of a conversation with the computer (Kemeny and
   Kurtz's rule 4).
4. **Help as the old IDE's pages.** The draft's help is a reference and a tutorial. The others also help
   while typing: closing lines added, snippets, syntax tips.
5. **A profiler as a later study.** Three of these IDEs ship one, and PureBasic's is a count of how often
   each line ran. QB64Rust already has that count: `qb64rust --coverage`.
6. **The form designer as an afterthought.** Every BASIC IDE after QuickBASIC is built around one: Visual
   Basic, Xojo, Gambas, PureBasic, WinFBE, VisualFBEditor. It still needs its forms runtime first
   (`..\basic-renaissance\09-form-builder.md`).

**What was kept from QuickBASIC on purpose, and why it may stay:** the empty editor at the start; a menu
bar, which Visual Basic, Visual Studio, Xojo, PureBasic and Gambas all still have; "OK" in the status line;
tidying each line, which Visual Studio still does for Visual Basic; the SUBs list, which PureBasic and
WinFBE have as a panel; and the classic blue theme, as an option only.

### Not found in those extracts

Visual Basic 6's editor options, Visual Studio's Hot
Reload for Visual Basic, whether PureBasic still has its variable viewer and color picker, whether
Gambas has an immediate console, and Xojo's remote debugging and "Analyze Project".

### Sources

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

## The panel on the IDE's study

From `docs\studies\01-the-ide.md` §10, moved on 2026-12-29. Claude role-played the panel on 2026-12-21, before step 1 was
built, so "today" here is that day. What still holds is in the study's §4 (the rules) and §8 (the order).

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

**The panel's recommendation:** the list of §6 and the order of §8. It was split on the order of steps 2 and 3,
and the user put the installer first.
