# Spec Delta

## MODIFIED Requirements

### Requirement: Finding all uses of a name

Search, Find All Uses, on Shift+F12, SHALL list the definition and every use of the name under the cursor, in all files
of the program, in the Search view at the left. Each SHALL be shown with its file, its line number and the text
of its line, and a click SHALL go to it. The list SHALL hold only uses of that name, not equal words in strings,
comments or other scopes.

#### Scenario: Uses in two files
- **WHEN** the cursor is on `greet`, which is used in `game.bas` and `turn.bm`, and the user presses Shift+F12
- **THEN** the Search view lists its definition and its uses in both files

#### Scenario: Going to a use
- **WHEN** the user clicks the use in `turn.bm`
- **THEN** `turn.bm` is in front with the cursor on it

#### Scenario: Not a name
- **WHEN** the cursor is on `PRINT` and the user presses Shift+F12
- **THEN** the status line says that no uses were found, and no panel opens

#### Scenario: The code is changed before the answer
- **WHEN** the user presses Shift+F12 and types before the uses are found
- **THEN** the status line says that the code was changed meanwhile, and no uses are listed
