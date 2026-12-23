# Spec Delta

## ADDED Requirements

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

Before a build the IDE SHALL save each open file of the program that has unsaved changes, and SHALL leave other open
files as they are. When one cannot be saved, nothing SHALL be built.

#### Scenario: Changes in two files
- **WHEN** `game.bas` and `turn.bm`, which it includes, have unsaved changes and the user presses F5
- **THEN** both are saved, and the program that runs has both changes

#### Scenario: Another program's file
- **WHEN** `other.bas`, a program of its own, has unsaved changes too
- **THEN** `other.bas` is not saved

## MODIFIED Requirements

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
