# running Specification

## Purpose

Building and starting the program from the window, with the result in one status line and a list of the
build's problems.

## Requirements

### Requirement: Run builds and starts the program

F5 and the Run button SHALL save the program, build it with `qb64rust` into an executable beside its file, and
start that executable in the program's folder. While the build runs, the status line SHALL say so and Run
SHALL not start a second build.

#### Scenario: A program that builds
- **WHEN** the program is `PRINT "Hello, world!"` and the user presses F5
- **THEN** the status line says "Building…", then "Running <name>", and the program's window opens

#### Scenario: Run pressed twice
- **WHEN** the user presses F5 again while a build runs
- **THEN** no second build starts

### Requirement: A failed build lists its problems

When the build fails, the IDE SHALL list each of the compiler's errors and warnings with its line, SHALL show
the first error in the status line, and SHALL move the cursor to a problem's line when the user clicks it. A
failure the compiler gives no message for SHALL be one error with the output's last lines.

#### Scenario: An error in the program
- **WHEN** the program has an error on line 3 and the user presses F5
- **THEN** the list holds that error with line 3, and a click on it puts the cursor on line 3

#### Scenario: The C++ build fails
- **WHEN** the compiler ends with a failure and prints no `error:` line
- **THEN** the list holds one error that ends with the output's last lines
