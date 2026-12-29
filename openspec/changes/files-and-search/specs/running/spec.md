# Spec Delta

## MODIFIED Requirements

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
