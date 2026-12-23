# Spec Delta

## ADDED Requirements

### Requirement: Save All writes every changed file

Save All in the File menu SHALL save each named file with unsaved changes. It SHALL not ask where to save a program
never saved.

#### Scenario: Two changed files and a new program
- **WHEN** `game.bas` and `turn.bm` have unsaved changes, an "Untitled" program is open, and the user chooses Save All
- **THEN** both files are written, no dialog opens, and the "Untitled" program is as it was

### Requirement: Recent programs

Open Recent in the File menu SHALL list the last ten files the user opened or saved under a name, newest first, each
with its folder. Choosing one SHALL open it. One that no longer exists SHALL be taken off the list when chosen, and
the status line SHALL say so.

#### Scenario: Open a recent program
- **WHEN** the user opened `game.bas` yesterday, starts the IDE and chooses it in Open Recent
- **THEN** `game.bas` is open in front

#### Scenario: A recent program that is gone
- **WHEN** `old.bas` was deleted and the user chooses it in Open Recent
- **THEN** the status line says that `old.bas` is gone, and it is no longer in the list

## MODIFIED Requirements

### Requirement: A new program can run before it is saved

The IDE SHALL start with a short program when it has no session to bring back, and Ctrl+N SHALL start an empty one
in a tab of its own. Until the user saves it, a new program SHALL be built from a file of its own in the temporary
folder, so that it can be checked and run. The title and the toolbar SHALL call it "Untitled".

#### Scenario: Run before saving
- **WHEN** the IDE has just started for the first time and the user presses F5
- **THEN** the program runs, and no dialog asks where to save it

#### Scenario: New beside an open program
- **WHEN** `game.bas` is open with unsaved changes and the user presses Ctrl+N
- **THEN** an empty "Untitled" program is in front, and `game.bas` is open behind it with its changes

### Requirement: Open shows a program

Ctrl+O and the Open button SHALL ask for a file, show its text in a tab of its own and make it the program that Run
builds and Save writes. It SHALL take the place of the program the IDE started with when that was never changed.

#### Scenario: Open a program
- **WHEN** the user opens `game.bas`
- **THEN** the editor shows its text, the title shows `game.bas`, and F5 builds `game.bas`

#### Scenario: The first file opened
- **WHEN** the IDE has started for the first time and the user opens `game.bas` without typing anything
- **THEN** `game.bas` is the only open file

### Requirement: Exit closes the IDE

Exit in the File menu SHALL close the IDE as the window's close button does, and keep unsaved work as it does.

#### Scenario: Exit
- **WHEN** the user chooses Exit in the File menu
- **THEN** the window closes and the language server stops

#### Scenario: Exit with unsaved changes
- **WHEN** `game.bas` has unsaved changes and the user chooses Exit
- **THEN** the window closes with no question, and the next start shows the changes
