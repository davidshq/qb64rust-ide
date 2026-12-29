# program-console Specification

## Purpose

A console program's text and input in the window's Output tab, and a way to end a program that hangs, so that what
it printed can still be read after it ended.

## Requirements

### Requirement: A console program runs in the Output tab

When a built program has a console, the IDE SHALL start it without a console window and SHALL show its text in the
Output tab, after the build's text, as the program prints it. On Windows the tab SHALL open when the program starts;
elsewhere it SHALL open at the program's first text. The text SHALL stay after the program ended. `CLS` SHALL clear the
program's text. When a console program starts while another one's console is in the tab, the earlier one SHALL be ended.

#### Scenario: A program that prints
- **WHEN** the program is `$CONSOLE:ONLY` and `PRINT "Hello"`, and the user presses F5
- **THEN** the Output tab opens with `Hello` after the build's text, and no console window opens

#### Scenario: After the end
- **WHEN** the program has ended with exit code 3
- **THEN** its text is still in the Output tab, and the status line says "game.exe ended with exit code 3"

#### Scenario: Reading while it prints
- **WHEN** the user has scrolled up in the Output tab and the program prints more
- **THEN** the lines in view stay, and a selection stays

### Requirement: A line can be typed for the program

While a program's console is in the Output tab, a box under its text SHALL take a line, and Enter SHALL send it to the
program and add it to the text. The box SHALL have the keys when the tab opens at the program's start, and the keys
SHALL go back to the code when the program ends. A character that the program's strings cannot hold SHALL not be sent,
and the status line SHALL say why.

#### Scenario: A question is answered
- **WHEN** the program runs `LINE INPUT "Name? ", n$` and the user types `Ada` and presses Enter
- **THEN** the program reads `Ada`, and the Output tab shows `Name? Ada`

#### Scenario: A character outside code page 437
- **WHEN** the program has no `$STRINGS:UTF8` and the user types `日` and presses Enter
- **THEN** nothing is sent, the box keeps the line, and the status line names `日` and `$STRINGS:UTF8`

### Requirement: A program can keep its own console window

Console in Its Own Window in the Run menu SHALL be a choice of each program, off at first and kept for the next start of
the IDE. While it is on, the program SHALL start in a console window of its own. The item SHALL be disabled where the
system opens no such window by itself.

#### Scenario: Turned on
- **WHEN** the user chooses Console in Its Own Window and presses F5
- **THEN** the program's console window opens, and the Output tab does not

### Requirement: Stop ends the program

Stop in the Run menu, on Shift+F5, SHALL end the program that was started last and runs still, and the status line SHALL
say so. The toolbar SHALL show Stop while a program that the IDE started runs. A build SHALL first end the program it
writes over. Closing the IDE SHALL end a program whose console is in the Output tab and one that runs with the debugger,
and SHALL leave one with a window of its own that was started without the debugger.

#### Scenario: A program that hangs
- **WHEN** the program is `DO: LOOP` and the user presses Shift+F5
- **THEN** it ends, the status line says that it was stopped, and Stop is gone from the toolbar

#### Scenario: Run while it runs
- **WHEN** `game.bas` runs still and the user presses F5 again
- **THEN** the running program ends, and the newly built one starts

#### Scenario: Closing the IDE
- **WHEN** a program with a window of its own runs, and the user closes the IDE
- **THEN** the program goes on if it was started with Ctrl+F5, and ends if it was started with F5
