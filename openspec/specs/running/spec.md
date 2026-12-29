# running Specification

## Purpose

Building and starting the program from the window, with the result in one status line and a list of the
build's problems.

## Requirements

### Requirement: Run builds and starts the program

F5, the Run button and Run in the Run menu SHALL save the program, build it with `qb64rust` into an executable beside its
file, and start that executable in the program's folder with the debugger. Ctrl+F5 and Run Without the Debugger in the
Run menu SHALL do the same without it. While the build runs, the status line SHALL say so and Run SHALL not start a
second build. While the program is stopped by the debugger, F5 SHALL continue it and build nothing.

#### Scenario: A program that builds
- **WHEN** the program is `PRINT "Hello, world!"` and the user presses F5
- **THEN** the status line says "Building…", then "Running <name>", and the program's window opens

#### Scenario: Run pressed twice
- **WHEN** the user presses F5 again while a build runs
- **THEN** no second build starts

#### Scenario: Ctrl+F5
- **WHEN** the program has a breakpoint on its first line and the user presses Ctrl+F5
- **THEN** it is built and started, and does not stop there

#### Scenario: F5 at a stop
- **WHEN** the program is stopped at a breakpoint and the user presses F5
- **THEN** nothing is built, and the program goes on

### Requirement: A failed build lists its problems

When the build fails, the IDE SHALL list each of the compiler's errors and warnings with its line in the
Problems tab of the bottom panel, SHALL show the first error in the status line, and SHALL move the cursor to a
problem's line when the user clicks it. A problem in another file, such as an include file or a C++ header of a
`DECLARE LIBRARY`, SHALL name that file, and a click on it SHALL open that file at that line. When the file is not
found, the cursor SHALL not move and the status line SHALL say so. A failure the compiler gives no message for
SHALL be one error with the output's last lines.

#### Scenario: An error in the program
- **WHEN** the program has an error on line 3 and the user presses F5
- **THEN** the Problems tab holds that error with line 3, and a click on it puts the cursor on line 3

#### Scenario: An error in an include file
- **WHEN** `turn.bm`, which `game.bas` includes, has an error on line 88 and the user clicks it in Problems
- **THEN** `turn.bm` is in front with the cursor on line 88

#### Scenario: An error in a C++ header
- **WHEN** the program declares a library whose header has an error on its line 1
- **THEN** the Problems tab and the status line say `bad.h, line 1: …`, not "Line 1"

#### Scenario: The C++ build fails
- **WHEN** the compiler ends with a failure and prints no `error:` line
- **THEN** the Problems tab holds one error that ends with the output's last lines

### Requirement: The build's full text can be read

The Output tab of the bottom panel SHALL hold everything the last build or check printed, its standard output and its
standard error, from the start of the build. A new build SHALL replace it. The text SHALL be selectable, so that it can
be copied. A build SHALL not open the Output tab.

#### Scenario: Output after a failed build
- **WHEN** a build fails and the user chooses the Output tab
- **THEN** it shows the compiler's whole output, including the lines that the Problems tab lists

#### Scenario: Output before any build
- **WHEN** no build has run and the user chooses Output in the View menu
- **THEN** the tab says that no build has run yet

### Requirement: An installed IDE uses its own compiler

The IDE SHALL use the compiler that the variable `QB64RUST` names; else the compiler in its own folder's
`qb64rust` folder; else the first `qb64rust` on `PATH`; else a release build in a checkout of QB64Rust beside it.

#### Scenario: A compiler in the IDE's folder and another on PATH
- **WHEN** the IDE's folder holds `qb64rust\qb64rust.exe`, `PATH` holds another `qb64rust`, and `QB64RUST` is not
  set
- **THEN** the IDE builds with the one in its own folder

#### Scenario: The variable still comes first
- **WHEN** `QB64RUST` names a compiler and the IDE's folder holds another
- **THEN** the IDE builds with the one `QB64RUST` names

### Requirement: A toolchain in the IDE's folder is given to the compiler

When the IDE's folder holds a `toolchain` folder, the compiler chosen is the one in the IDE's own `qb64rust`
folder, and the variable `QB64RUST_TOOLCHAIN_ROOT` is not set, the IDE SHALL start the compiler with
`QB64RUST_TOOLCHAIN_ROOT` naming that folder. Any other compiler SHALL be started without it, so that it finds its
own toolchain.

#### Scenario: A toolchain beside the IDE
- **WHEN** the IDE's folder holds `toolchain`, the variable is not set, and the user runs a program
- **THEN** the compiler builds it with that toolchain

#### Scenario: The user's own toolchain
- **WHEN** `QB64RUST_TOOLCHAIN_ROOT` is set and the IDE's folder holds `toolchain`
- **THEN** the compiler is started with the variable as the user set it

#### Scenario: Another compiler
- **WHEN** `QB64RUST` names a compiler outside the IDE's folder and the IDE's folder holds `toolchain`
- **THEN** that compiler is started without `QB64RUST_TOOLCHAIN_ROOT` from the IDE

### Requirement: Run builds the program of the file in front

When the file in front is part of another program, Run SHALL build that program. The toolbar SHALL name the program
that Run builds when it is not the file in front. When the file in front is an include file and no program is known to
include it, Run SHALL build nothing and the status line SHALL say why.

#### Scenario: An include file in front
- **WHEN** `turn.bm` is in front, `game.bas` includes it, and the user presses F5
- **THEN** `game.bas` is built and started, and the toolbar named `game.bas` as what Run builds

#### Scenario: A program that is not open
- **WHEN** `turn.bm` is the only open file and `game.bas` in its folder includes it
- **THEN** F5 builds and starts `game.bas`

#### Scenario: No program includes it
- **WHEN** `lib.bm` is in front, no program includes it, and the user presses F5
- **THEN** nothing is built, and the status line says that no program includes `lib.bm`

### Requirement: Run saves the program's changed files

Before a build the IDE SHALL save each open file of the program that has unsaved changes. It SHALL also save each open
plain text file that the user changed in the program's folder or below it, since a program can include a file of any name.
It SHALL leave other open files as they are. When one cannot be saved, nothing SHALL be built.

#### Scenario: Changes in two files
- **WHEN** `game.bas` and `turn.bm`, which it includes, have unsaved changes and the user presses F5
- **THEN** both are saved, and the program that runs has both changes

#### Scenario: Another program's file
- **WHEN** `other.bas`, a program of its own, has unsaved changes too
- **THEN** `other.bas` is not saved

#### Scenario: Plain text that is included
- **WHEN** `game.bas` includes `lib.txt` beside it, `lib.txt` has unsaved changes, and the user presses F5 in `game.bas`
- **THEN** `lib.txt` is saved, and the program that runs has its changes

#### Scenario: A file that the program writes
- **WHEN** `out.txt` is open and unchanged, `game.bas` beside it wrote binary data to it, and the user presses F5 again
- **THEN** `game.bas` is built and runs, and `out.txt` is not written

### Requirement: A program can be built without being started

Build Only in the Run menu, on Ctrl+Shift+B, SHALL save and build the program as Run does, and SHALL not start it. The
status line SHALL name the executable built.

#### Scenario: Build Only
- **WHEN** `game.bas` is in front and the user presses Ctrl+Shift+B
- **THEN** `game.exe` is built beside it, nothing starts, and the status line says "Built game.exe"

### Requirement: A program can be checked without being built

Check Without Building in the Run menu, on Ctrl+F7, SHALL save the program's changed files as Run does, and SHALL list
the compiler's errors and its warnings about likely mistakes in Problems. It SHALL write no other file beside the
program.

#### Scenario: No error
- **WHEN** the program has no error and the user presses Ctrl+F7
- **THEN** the status line says "No errors found", and no executable was written

#### Scenario: A warning
- **WHEN** the program has a variable that is never used
- **THEN** Problems holds that warning, and the status line says "No errors found, 1 warning"

### Requirement: A program gets a command line

Command Line in the Run menu SHALL ask above the code for the text that the program reads with `COMMAND$`. Enter SHALL
keep it for that program, for later starts of the IDE too, and SHALL not run the program. Esc SHALL change nothing. The
toolbar SHALL show the command line of the program that Run builds. The command line of a program never saved SHALL stay
with it when it is saved.

#### Scenario: A command line
- **WHEN** the user gives `game.bas` the command line `/level 3` and presses F5
- **THEN** `COMMAND$` is `/level 3` in the program, and the toolbar shows `game.bas /level 3`

#### Scenario: Another program
- **WHEN** `other.bas` is brought to the front
- **THEN** the toolbar shows no command line, and `other.bas` runs without one
