# running Specification

## Purpose

Building and starting the program from the window, with the result in one status line and a list of the
build's problems.

## Requirements

### Requirement: Run builds and starts the program

F5, Ctrl+F5, the Run button and Run in the Run menu SHALL save the program, build it with `qb64rust` into an
executable beside its file, and start that executable in the program's folder. While the build runs, the status
line SHALL say so and Run SHALL not start a second build.

#### Scenario: A program that builds
- **WHEN** the program is `PRINT "Hello, world!"` and the user presses F5
- **THEN** the status line says "Building…", then "Running <name>", and the program's window opens

#### Scenario: Run pressed twice
- **WHEN** the user presses F5 again while a build runs
- **THEN** no second build starts

#### Scenario: Ctrl+F5
- **WHEN** the program is `PRINT "Hello, world!"` and the user presses Ctrl+F5
- **THEN** it is built and started as with F5

### Requirement: A failed build lists its problems

When the build fails, the IDE SHALL list each of the compiler's errors and warnings with its line in the
Problems tab of the bottom panel, SHALL show the first error in the status line, and SHALL move the cursor to a
problem's line when the user clicks it. A problem in another file, such as a C++ header of a `DECLARE LIBRARY`,
SHALL name that file, and a click on it SHALL not move the cursor. A failure the compiler gives no message for
SHALL be one error with the output's last lines.

#### Scenario: An error in the program
- **WHEN** the program has an error on line 3 and the user presses F5
- **THEN** the Problems tab holds that error with line 3, and a click on it puts the cursor on line 3

#### Scenario: An error in a C++ header
- **WHEN** the program declares a library whose header has an error on its line 1
- **THEN** the Problems tab and the status line say `bad.h, line 1: …`, not "Line 1"

#### Scenario: The C++ build fails
- **WHEN** the compiler ends with a failure and prints no `error:` line
- **THEN** the Problems tab holds one error that ends with the output's last lines

### Requirement: The build's full text can be read

The Output tab of the bottom panel SHALL hold everything the last build printed, its standard output and its
standard error, from the start of the build. A new build SHALL replace it. The Output tab SHALL not open on its
own.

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
