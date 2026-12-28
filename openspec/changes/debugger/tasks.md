# Tasks

Standing rules: QB64Rust's `AGENTS.md`. The window tests use a stand-in for the adapter, as they do for the language
server. A step is checked with the tests of what it changed; the whole test run is in group 7.

## 1. The adapter's client, and four measurements

- [x] 1.1 Write `src\dap_client.rs`: start `qb64rust dap` with the toolchain that a build gets, requests, answers, events,
  the adapter's own request `runInTerminal`, and a stand-in (design D3, D5); verify by unit tests of each kind of message,
  of a refused `initialize` and of an adapter that ends
- [x] 1.2 Measure with the real adapter: a program with only a window, started as D3 says, opens no console window and stops
  at a breakpoint; and what brings the IDE to the front over it (D12); verify by the results written into `design.md`
- [x] 1.3 Measure what `COMMAND$` holds with and without the debugger for `/level 3`, `"a b" c` and a text with a quote in
  it; verify by the results in `design.md`, and make both the same
- [x] 1.4 Measure what is left when the client is ended from the Task Manager, with the program running and with it
  stopped, with a console and with only a window; verify by the results in `design.md`, and by no process left behind

## 2. Breakpoints

- [x] 2.1 Write the function that finds a line of an old text in a new one (D7), and `src\breakpoints.rs` over it: set,
  remove, move, `breakpoints.json` (D8, D9); verify by unit tests of a line added, deleted and joined, of Undo, of a file
  that became shorter and of a damaged `breakpoints.json`
- [x] 2.2 Draw the margin, and take F9 and clicks in it (D10); verify by window tests of the first three requirements of the
  spec `breakpoints`, a click on a fold icon among them, and by a screenshot in each theme
- [x] 2.3 The Breakpoints tab, and Remove All Breakpoints; verify by window tests of the requirement "Breakpoints are
  listed"

## 3. Running with the debugger

F5 stays as it is in this group (design D14).

- [x] 3.1 Build with `--debug` and start a session, not yet on a key (D1, D2); verify by window tests that start one
  directly
- [x] 3.2 Make `Running` hold a plain or a debugged program: the Output tab, typed input, the exit code, Stop, a new build
  and closing the IDE (D4, D5); verify by window tests of "A program run with the debugger behaves as without" and "Stop
  ends the debugged program"
- [x] 3.3 Run without the debugger when it does not start, and say so when it ends unexpectedly (D13); verify by window
  tests with a stand-in that refuses and one that ends

## 4. Stopping and going on

- [x] 4.1 Show a stop: the file, the line, the status line, coming to the front (D12); verify by window tests of "A stop
  shows its line"
- [x] 4.2 Continue, the three steps, starting stopped, Run to the Cursor and Pause, with the Debug menu and the toolbar
  (D6, D11); verify by window tests of each scenario of these requirements and of the toolbar's
- [x] 4.3 Breakpoints that change while the program runs, move to the line it can stop on, or are not in the program;
  verify by window tests of the last two requirements of the spec `breakpoints`
- [x] 4.4 Stop where a runtime error happens, and the choice kept for each program (D9); verify by window tests, a restart
  among them
- [x] 4.5 Match lines to the text that was built (D7); verify by a window test of "The code can be edited while the program
  runs"
- [x] 4.6 Give F5 the debugger, and Ctrl+F5 its own command, Run Without the Debugger (D14); verify by window tests of the
  spec `running`

## 5. The call stack and the values

- [x] 5.1 The Call Stack tab; verify by a window test of the caller's line and variables
- [x] 5.2 Write `src\values.rs` and the Variables tab: rows that open, what changed, no flicker (D6); verify by unit tests
  of the rows and window tests of the first three requirements of the spec `program-values`
- [x] 5.3 The Watch tab, Watch This Name, and the list kept for each program; verify by window tests, a restart among them
- [x] 5.4 The value under the mouse; verify by a window test with a stop and one without
- [x] 5.5 Changing a value; verify by window tests of a number, a string, a refused value and Esc
- [x] 5.6 The side panels when the program ends; verify by window tests of "The debugger's panels come and go with the
  stop"

## 6. The health check

- [x] 6.1 Check that the debugger starts and answers `initialize`; verify by unit tests of the six parts, and look for
  "five parts" in `installer\sandbox\` and correct what reads the report

## 7. Checks of the whole

- [x] 7.1 Run `cargo fmt --check`, `cargo clippy --all-targets` and `cargo test`; verify all three end clean
- [x] 7.2 Drive the IDE with the released `qb64rust` 0.11.0 through gpui-kit's driver: a console program that asks for
  input, a program with a window, a program of several files, an endless loop, a runtime error with and without a handler,
  Stop from each state; verify by screenshots, and by no process left behind after the IDE was closed or ended from the
  Task Manager, as measured in 1.4
- [x] 7.3 Update `README.md`, `CHANGELOG.md` and study 01 (§5 to §8, and the rows of §12 that are now measured), and add to
  QB64Rust's `docs\todo\someday\tools.md` a stop only at errors that nothing handles; verify by reading each against the
  window

## Workflow follow-up

- Archive the change once the user has looked at the window.
- The next change of step 3 is the Immediate tab, after the evaluator of BASIC expressions in `qb64rust dap`.
