# Design

## Context

`qb64rust dap` is a debug adapter: a program that speaks the Debug Adapter Protocol over its pipes. It sits in front of the
toolchain's `lldb-dap` and shows a debug build in BASIC's terms. Its spec is QB64Rust's
`openspec\specs\editor\debug-adapter\spec.md`. The VS Code extension uses it already.

**Measured** on Windows on 2026-12-27, with the released `qb64rust` 0.11.0 and a small script as the adapter's client:

| What | Result |
|---|---|
| Building a small program, plain and `--debug` | 1.0 s and 0.9 s |
| Building Civil War Strategy, plain and `--debug` | 5.0 s and 5.1 s |
| The first `--debug` build after an install | about 3 s more, once |
| A loop of 20 million additions, plain and debug build | 0.30 s for both |
| The same loop with the debugger attached | 0.38 s |
| The executable of a small program | 373 KB plain, 801 KB debug |
| From starting the adapter to the program's start | 0.7 to 1.1 s |
| A step, with the stack and the variables read | about 0.01 s |
| A breakpoint set while the program runs, and Pause | both stop it within about 0.1 s |
| Pause while the program waits in `_LIMIT`, `_DELAY`, `SLEEP` or `INPUT`, with 0.11.0 | it stops, but **the adapter gives no line**, and a step from there gives none either |
| A breakpoint on a remark | the adapter answers with the line it chose, a later one |
| Input typed on the started process's pipe | the program's `INPUT` reads it |
| `disconnect` with `terminateDebuggee` | the program is gone in 0.1 s, and its file can be deleted at once |
| Ending the process that the client started | **does not end the program** |
| A program with only a window, its command started with `CREATE_NO_WINDOW` | no console window; it stops at its breakpoint |
| `SetForegroundWindow` from a window that is not in front, at a stop | Windows allows it, since the program in front is being debugged. With an ordinary program in front it refuses |
| `COMMAND$` of ten command lines, cut into words by Windows' `CommandLineToArgvW` | the same as in a plain start, wildcards and empty words too |
| `COMMAND$` when the text is given as one word, or cut at its blanks | other than in a plain start for text with quotes |
| The client ended from outside, the program running or stopped, with a console in the Output tab, one of its own, or only a window | nothing is left after 1 to 3 s: no program, no `lldb-dap`, no `lldb-server` |

**What the editor component gives** (read in the source of `gpui-base` 1.0.0): decorations of a line, with a background and
one icon in the margin (`LineDecorationProvider`), and `hit_test`, which says whether a point is in the margin, in which
column, and beside which line. Only one provider's icons are painted.

## Goals / Non-Goals

**Goals:** a program that never stops runs with F5 as it does today; the window code can be tested without a debugger.

**Non-Goals:** more than one debugged program at a time; attaching to a program that the IDE did not start; other systems
than Windows, though nothing here is written for Windows only except coming to the front.

## Decisions

**D1. F5 always uses the debugger, also without breakpoints.** Study 01 §5a left this to the measurement: a debug build was
to be used only with breakpoints if it was much slower. It is not. So Pause and a new breakpoint work in any program run
with F5, and a runtime error always shows its line. The cost is up to a second at the start. *Alternative:* the debugger
only when a breakpoint is set. That saves the second, but a program that hangs could not be paused.

**D2. A debug build goes to the usual place.** `qb64rust --debug` writes the executable that Run writes, and its symbol
file beside it. The program finds its data files as always. A plain build removes the symbol file. *Alternative:* an
executable with another name, so that the plain one is kept. It would add a second file beside each program, and a program
that reads its own name would see another one.

**D3. The IDE starts the program, not the debugger.** `launch` names `integratedTerminal` as the console. The adapter then
asks the client, with the request `runInTerminal`, to run a command that becomes the program. The IDE runs it as it runs a
program today: with pipes for the Output tab, or with a console window of its own. So text, typed input and `CLS` work as
they do now. The command itself is a console program, so for a program with only a window it is started without a console
window. *Alternative:* `internalConsole`, where `lldb-dap` starts the program. The program then gets no input.

**D4. Stop is a request, not the end of a process.** The started process is not the program (measured), so Stop sends
`disconnect` with `terminateDebuggee`. When the adapter has not answered after two seconds, the IDE ends the adapter and
then the program, by the process id of the event `process`. The exit code is the one of the event `exited`. A debugged
program ends with the IDE, also one with its own window: without its debugger it could stay stopped for ever.

**D5. The parts.**

| Module | What it holds | Knows the window |
|---|---|---|
| `src\dap_client.rs` | The adapter's process, its messages, requests and answers, and a stand-in for tests | No |
| `src\breakpoints.rs` | The breakpoints of all files, how they move, `breakpoints.json` | No |
| `src\debugging.rs` | The session: its states, the commands, what a stop shows | Yes |
| `src\values.rs` | The rows of Variables and Watch, what is open, what changed | No |
| `src\debug_panels.rs` | Drawing the four tabs and the margin | Yes |

The framing of messages is the language server's, so `read_message` and `write_message` are shared with
`src\lsp_client.rs`. `Running` in `src\running.rs` holds either a plain program or a debugged one, so that Stop, the status
line and the Output tab have one way for both.

**D6. A session has four states:** starting, running, stopped, ended. Answers about a stop carry the stop's number, and one
that comes after the program went on is dropped. For the first 200 ms after a step the old values, grayed, and the
toolbar's buttons stay on the screen, so that quick steps do not flicker.

**D7. Lines are matched to the text that was built.** At the start of a session the IDE keeps the text of the program's
files. The adapter's lines are lines of that text. When a file was changed since, one function finds the line of the new
text for a line of the old one, through the difference of the two (`similar`, which the local history uses). It also says
when the line is gone; the next line to run is then shown at the nearest one above. *Alternative:* no changes to the code
while a program runs. That would stop a person from fixing the mistake they just found.

**D8. A breakpoint moves by D7's function**, given the text before and after each change; one whose line is gone is
removed. Undo, and a file that another program changed while it is open, need nothing of their own.

**D9. Breakpoints are kept by file, in `breakpoints.json`** in the data folder, and not in the session: they stay when a tab
is closed. Each entry has the file and the line's number, and one past the end of the file is dropped when the file is
opened. The watch list and Stop Where an Error Happens belong to the program, so they go into `programs.json`.
*Alternative:* the line's text too, to find it again in a file that changed while the IDE was closed. Left out: it is a
second way to find a line, for a rare case.

**D10. The margin.** One provider draws all of it, since only one provider's icons are painted: a filled circle for a
breakpoint, a hollow one for a breakpoint that the program does not have, an arrow for the next line. A line with a
breakpoint that is also the next one shows the circle; its background says that it is next. A click counts in the columns of
the line numbers and the icons, not on the fold icons.

**D11. The keys are Visual Studio's**: F9, F10, F11, Shift+F11, Ctrl+F10, and Shift+F5 as today. They are in its
documentation, as is F10 starting the program stopped
(<https://learn.microsoft.com/en-us/visualstudio/ide/default-keyboard-shortcuts-in-visual-studio>). Pause has no key: Visual
Studio's is Ctrl+Alt+Break, and many keyboards have no Break key. While the program's own window has the keys, none of
these reach the IDE.

**D12. Coming to the front.** Windows lets a program come to the front only when it may. It allows that when the program in
front is being debugged, which it is at a stop (measured), so gpui's `activate_window` is enough. When the IDE is not in
front half a second later, its button in the taskbar flashes. A debugged window does not redraw itself while the program
is stopped; the README says so.

**D13. When F5 cannot debug, it runs.** If the adapter refuses `initialize`, the IDE starts the executable just built as
Ctrl+F5 does. A learner whose toolchain has no debugger can still run a program.

**D14. F5 changes last.** Until a stop is shown and the program can go on from it, F5 runs as before, and the tests start
a session directly. So the IDE is whole after each group of tasks, and each can be committed.

## Risks / Trade-offs

- **The IDE can end without its closing steps**, by a crash or from the Task Manager. A stopped program could then stay
  for ever. → Nothing is left (measured): the adapter ends when its input closes, and the program with it. So no job of
  Windows is needed.
- **A breakpoint can be on another line** when another program changed the file while the IDE was closed (D9). → Its mark
  shows where it is.
- **A program with an `ON ERROR` handler stops at each error it handles.** The adapter stops before a handler is looked
  for. → Continue goes on into the handler, and Stop Where an Error Happens turns it off for that program. A stop only at
  errors that nothing handles would be better, and is a change in QB64Rust; task 7.3 records it there.
- **Pause shows no line while the program waits**, as most programs with a window do nearly all the time. The adapter runs
  `lldb` through `lldb-server`, and `lldb` then knows none of Windows' DLLs, so it finds no way from the wait back to the
  BASIC line. Without `lldb-server` it does (measured), but then loses the end of a step now and then, which is why
  QB64Rust uses it. → The status line says that the program stopped outside its own lines and that a breakpoint stops it at
  one, and the old values stay dimmed. QB64Rust's adapter finds the line from the first release after 0.11.0: it gives
  `lldb` the few DLLs that a wait goes through (`crates\dap\src\waits.rs` there). The IDE needs no change for it.
- **A stop needs more stack than Windows gives a main thread**, in a debug build of the IDE: about 1.2 MB, where it gets 1.
  → `build.rs` asks for 8 MB, as on Linux.
- **An executable given to others after F5 is the debug build**, twice as large for a small program. → `README.md` says to
  use Build Only for that.
- **The adapter takes the command line as words**, where a plain start gives the program the text as typed. → The IDE cuts
  it with Windows' own function, and the program then finds the same words (measured).
- **A large array has many elements.** → The adapter gives at most 1,000 on each level, and says so. The list asks for
  them only when the row is opened.
- **An editor component before a new version.** The margin rests on `hit_test` and one provider's icons. → The window tests
  cover both.

## Open Questions

None that change what is built. Whether breakpoints get conditions, and whether a program can stop when a variable changes,
are for a later change; the adapter has both.
