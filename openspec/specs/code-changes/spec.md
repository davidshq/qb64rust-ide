# code-changes Specification

## Purpose
Changes of the code that the language server works out: rename, quick fixes and format. Each is made whole or not at
all, and Undo takes it back.

## Requirements

### Requirement: Rename

Edit, Rename, on F2, SHALL ask for a new name for the name under the cursor, with the old one filled in and selected.
Enter SHALL change every use the language server finds, in all files of the program. Files that are not open SHALL be
opened behind the file in front. No file SHALL be saved, and the status line SHALL say how many places in how many files
were changed.

#### Scenario: A SUB used in two files
- **WHEN** the cursor is on `greet` in `game.bas`, `turn.bm` calls it and is not open, and the user presses F2, types
  `hello` and presses Enter
- **THEN** both files hold `hello`, both have unsaved changes, `game.bas` is in front, and the files on disk are
  unchanged

#### Scenario: Undo
- **WHEN** the user presses Ctrl+Z after that
- **THEN** every use in `game.bas` is `greet` again

#### Scenario: Esc
- **WHEN** the user presses F2 and then Esc
- **THEN** nothing is changed and the cursor is in the code where it was

### Requirement: A refused rename changes nothing

When the server refuses a rename, the IDE SHALL show the server's reason and SHALL change no file. A refused new name
SHALL leave the question open.

#### Scenario: A name that is taken
- **WHEN** the user renames `greet` to `total`, which the program has
- **THEN** the question stays open with the reason, and no file is changed

#### Scenario: Nothing to rename
- **WHEN** the cursor is on `PRINT` and the user presses F2
- **THEN** no question opens and the status line gives the reason

#### Scenario: A file that cannot be read
- **WHEN** a rename needs a file that is not open and cannot be read
- **THEN** no file is changed, and the reason names the file

### Requirement: Format

Edit, Format This File, on Shift+Alt+F, SHALL lay out the file in front as the language server does with the program's
settings. One Undo SHALL take it back. The cursor SHALL stay in its line. When the program cannot be formatted, nothing
SHALL change and the status line SHALL give the server's reason.

#### Scenario: A file to lay out
- **WHEN** the file holds `print who$` in a SUB with no indent, and the user presses Shift+Alt+F
- **THEN** it is indented as the server gives it, the file is not saved, and Ctrl+Z restores it

#### Scenario: Nothing to change
- **WHEN** the file is laid out already
- **THEN** the text is unchanged and the status line says so

#### Scenario: A program with an error
- **WHEN** the program holds `PRINT (1`
- **THEN** the text is unchanged and the status line says that it was not formatted, and why

### Requirement: Quick fixes

Edit, Quick Fix, on Ctrl+., SHALL show a menu of what the language server offers at the cursor or for the selected
lines. The chosen one SHALL be made in the code, and one Undo SHALL take it back. When there is none, the status line
SHALL say so.

#### Scenario: An extension that is not turned on
- **WHEN** a saved file holds `ENUM Hue` with no `$EXTENSIONS` line, and the user presses Ctrl+. there and chooses "Add
  the line `$EXTENSIONS:ENUM`"
- **THEN** the line is the file's first

#### Scenario: A one-line IF
- **WHEN** the user presses Ctrl+. on `IF x THEN PRINT x` and chooses "Convert to block IF"
- **THEN** the line is a block of three lines

#### Scenario: None
- **WHEN** the user presses Ctrl+. where the server offers nothing
- **THEN** no menu opens and the status line says that there is no quick fix here

### Requirement: An edit is made only to the text it is for

When a file was changed between a request and its answer, the IDE SHALL make none of the answer's changes, in any file,
and SHALL say so.

#### Scenario: A key pressed meanwhile
- **WHEN** the user presses Shift+Alt+F and types a letter before the server answers
- **THEN** the letter stays, the file is not laid out, and the status line says why
