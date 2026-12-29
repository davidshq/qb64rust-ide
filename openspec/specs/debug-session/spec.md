# debug-session Specification

## Purpose
Running a program with the debugger: what makes it stop, how it goes on from there line by line, and which SUB called
which, so that a person can see where a program goes wrong.

## Requirements

### Requirement: A program run with the debugger behaves as without

A program started with F5 SHALL get the same folder, command line, console and typed input as with Ctrl+F5, and its exit
code SHALL be shown at its end. While nothing stops it, the window SHALL look as it does for Ctrl+F5, but for Pause and
the breakpoints.

#### Scenario: Nothing stops it
- **WHEN** `game.bas` has no breakpoint and no error, and the user presses F5
- **THEN** it runs to its end, no panel of the debugger opens, and the status line says "game.exe ended"

#### Scenario: Typed input
- **WHEN** the program runs `INPUT n` with its console in the Output tab, and the user types `21` and Enter
- **THEN** `n` is 21

#### Scenario: Console in Its Own Window
- **WHEN** that choice is on and the user presses F5
- **THEN** the program's console window opens and takes the input, and breakpoints stop the program

### Requirement: A stop shows its line

When the program stops, the IDE SHALL come to the front, open the file if it is not open, bring the line into view, and
show it as the line that runs next. The status line SHALL name the file, the line, the SUB or FUNCTION, and the error if
there was one. When the system does not let the IDE come to the front, it SHALL ask for attention in the taskbar.

#### Scenario: A breakpoint in an include file
- **WHEN** `battle.bm` is not open and the program stops at its breakpoint on line 46, in `ResolveBattle`
- **THEN** `battle.bm` is in front with line 46 marked, and the status line says "Stopped at battle.bm, line 46, in
  ResolveBattle"

### Requirement: The program goes on line by line

While the program is stopped, F5 SHALL continue it, F10 SHALL run the line and stop at the next one, F11 SHALL stop in the
SUB or FUNCTION that the line calls, and Shift+F11 SHALL run to the caller. Each SHALL be in the Debug menu, and disabled
there while it can do nothing.

#### Scenario: Step over a call
- **WHEN** the program is stopped on `CALL show(x)` on line 3 and the user presses F10
- **THEN** it stops on line 4

#### Scenario: Step into and out
- **WHEN** the program is stopped there and the user presses F11, then Shift+F11
- **THEN** it stops at the first statement of `SUB show`, then on line 4

#### Scenario: A step that waits for input
- **WHEN** the user steps over a line that asks for input
- **THEN** the status line says that the program runs, and it stops at the next line once the input was given

### Requirement: The program can start stopped

When no program runs, F10 and F11 SHALL build the program as F5 does and stop it at its first statement.

#### Scenario: F10 with no program running
- **WHEN** the first statement of `game.bas` is on line 3 and the user presses F10
- **THEN** the program is built and is stopped on line 3

### Requirement: Run to the Cursor

Run to the Cursor in the Debug menu, on Ctrl+F10, SHALL run the program until it reaches the cursor's line, and SHALL start
it first when it does not run. It SHALL leave no breakpoint, also when something else stops the program before.

#### Scenario: A line further down
- **WHEN** the program is stopped on line 3, the cursor is on line 20, and the user presses Ctrl+F10
- **THEN** it stops on line 20, and line 20 has no breakpoint

### Requirement: A running program can be paused

Pause in the Debug menu and on the toolbar SHALL stop the program at the BASIC line it is at.

#### Scenario: An endless loop
- **WHEN** the program runs `DO: x = x + 1: LOOP` on line 5 and the user chooses Pause
- **THEN** it stops on line 5

### Requirement: The program stops where a runtime error happens

A program run with the debugger SHALL stop at the line that raises a runtime error, with the error's number and text in
the status line. Stop Where an Error Happens in the Debug menu SHALL turn this off and on for each program. It SHALL be
on at first and kept for the next start of the IDE.

#### Scenario: Error 5
- **WHEN** line 7 raises error 5
- **THEN** the program is stopped on line 7, and the status line says "Error 5: Illegal function call", with the line

#### Scenario: Turned off for a program that handles its errors
- **WHEN** the choice is off, and the program has an `ON ERROR` handler for the error
- **THEN** the program runs on through its handler without a stop

### Requirement: The call stack

While the program is stopped, the Call Stack tab of the left panel SHALL list the SUBs and FUNCTIONs that run, the
innermost first, each with its file and line. A click on one SHALL show its line and its variables.

#### Scenario: The caller
- **WHEN** the program is stopped in `SUB show`, called from line 3, and the user clicks "Main module" in the list
- **THEN** line 3 is in view, marked as a call that has not returned, and Variables shows the main module's

### Requirement: Stop ends the debugged program

Stop, a new build of the program, and closing the IDE SHALL end a program run with the debugger, whether it is stopped or
runs, also one with its own window. Its executable SHALL be free to be written at once.

#### Scenario: Stop while it is stopped
- **WHEN** the program is stopped at a breakpoint and the user presses Shift+F5
- **THEN** the program ends, no line is marked as the next one, and the status line says that it was stopped

#### Scenario: Ctrl+F5 while it is stopped
- **WHEN** the program is stopped at a breakpoint and the user presses Ctrl+F5
- **THEN** it ends, and is built and started without the debugger

### Requirement: The code can be edited while the program runs

The code SHALL stay open to changes while a program runs or is stopped. The program SHALL go on as it was built, the lines
shown SHALL be those of the same text, and at a stop the status line SHALL say when the file was changed since the build.

#### Scenario: A line added above
- **WHEN** the program is stopped on line 10, the user adds a line at the top and presses F10
- **THEN** the mark is beside the text that was line 11 when the program was built, now line 12

### Requirement: A debugger that does not start does not keep the program from running

When the debugger cannot be started, F5 SHALL run the program without it, and the status line SHALL say why. When the
debugger ends unexpectedly, the program SHALL be ended and the status line SHALL say so.

#### Scenario: No debugger in the toolchain
- **WHEN** the toolchain in use has no `lldb-dap` and the user presses F5
- **THEN** the program runs, and the status line says that it runs without the debugger, and why
