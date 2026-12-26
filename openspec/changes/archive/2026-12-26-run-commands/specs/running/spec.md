# Spec Delta

## ADDED Requirements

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

## MODIFIED Requirements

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
