# breakpoints Specification

## Purpose
The lines at which a program run with the debugger stops: how they are set, shown, listed and kept from one start of the
IDE to the next.

## Requirements

### Requirement: A breakpoint is set and removed on a line

F9, Breakpoint on This Line in the Debug menu, and a click in the margin beside a line SHALL set a breakpoint there, or
remove the one that is there. A click in the margin SHALL not move the cursor. The line SHALL show a mark in the margin.

#### Scenario: F9
- **WHEN** the cursor is on line 5 and the user presses F9 twice
- **THEN** line 5 has a mark after the first press, and none after the second

#### Scenario: A click in the margin
- **WHEN** the cursor is on line 1 and the user clicks beside line 8
- **THEN** line 8 has a mark, and the cursor is still on line 1

#### Scenario: A block is folded
- **WHEN** the user clicks the icon that folds a block
- **THEN** the block folds, and no breakpoint is set

### Requirement: A breakpoint moves with its line

When lines are added or removed above a breakpoint, it SHALL stay on the same text. When its whole line is deleted, it
SHALL be removed.

#### Scenario: A line added above
- **WHEN** line 5 has a breakpoint and the user adds a line above it
- **THEN** the breakpoint is on line 6, beside the same text

#### Scenario: The line deleted
- **WHEN** the user deletes the line that has the breakpoint
- **THEN** no line has a mark

### Requirement: Breakpoints are kept

The breakpoints of a saved file SHALL be there again after its tab was closed and after a restart of the IDE. Those of a
program never saved SHALL go along when it is saved.

#### Scenario: After a restart
- **WHEN** `game.bas` has a breakpoint on line 5, and the IDE is closed and started again
- **THEN** line 5 of `game.bas` has its mark

#### Scenario: The file became shorter meanwhile
- **WHEN** another program cut `game.bas` to 3 lines while the IDE was closed
- **THEN** the breakpoint of line 5 is gone, and those on lines 1 to 3 are there

### Requirement: Breakpoints are listed

The Run and Debug view, which View, Run and Debug opens, SHALL list the breakpoints of every file with the file, the
line and its text. A click SHALL go to the line, and each row SHALL have a ✕ that removes it. Remove All Breakpoints in
the Debug menu SHALL remove all of them.

#### Scenario: A breakpoint of a closed file
- **WHEN** `turn.bm` has a breakpoint on line 88, is not open, and the user clicks it in the list
- **THEN** `turn.bm` opens with the cursor on line 88

### Requirement: Breakpoints can change while the program runs

A breakpoint set or removed while a program runs with the debugger SHALL take effect at once, whether the program is
stopped or not.

#### Scenario: Set in a running loop
- **WHEN** the program loops over line 5 without end and the user sets a breakpoint there
- **THEN** the program stops on line 5

#### Scenario: A program saved for the first time while it runs
- **WHEN** a program never saved runs with a breakpoint on line 2, and the user saves it as `mine.bas`
- **THEN** the running program does not stop there any more, and the mark in `mine.bas` is hollow until it ends

#### Scenario: Save As while the program runs
- **WHEN** `game.bas` runs with a breakpoint on line 5, and the user saves it as `copy.bas`
- **THEN** the running program keeps the breakpoint of `game.bas`, and the mark in `copy.bas` is hollow until it ends

### Requirement: A breakpoint shows where the program can stop

When the program cannot stop on a breakpoint's line, such as a remark, but can on a later one, the mark SHALL move there. A
breakpoint that the running program does not have SHALL be shown hollow until the program ends. So SHALL every breakpoint
while a program runs without the debugger.

#### Scenario: A remark
- **WHEN** line 2 is a remark with a breakpoint, line 4 is the next statement, and the program is started with F5
- **THEN** the program stops on line 4, and the mark is on line 4

#### Scenario: Another program's file
- **WHEN** `other.bas` has a breakpoint and `game.bas` runs
- **THEN** the mark in `other.bas` is hollow, and is filled again when `game.bas` has ended

#### Scenario: Without the debugger
- **WHEN** `game.bas` has a breakpoint and the user starts it with Ctrl+F5
- **THEN** the mark is hollow, and is filled again when the program has ended
