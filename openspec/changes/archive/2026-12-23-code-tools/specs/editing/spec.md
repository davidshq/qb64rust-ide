# Spec Delta

## ADDED Requirements

### Requirement: The parameter hint

After `(`, `,` or a blank is typed in a call, the IDE SHALL show the form of the SUB, FUNCTION or statement above the
line, with the current argument marked. It SHALL follow the cursor, and SHALL close when the cursor leaves the call.
Edit, Parameter Hint, on Ctrl+Shift+Space, SHALL show it at any time. Esc SHALL close it and SHALL do nothing else.

#### Scenario: The second argument
- **WHEN** the program has `SUB greet (who$, times)` and the user types `greet "Ann", `
- **THEN** `SUB greet (who$, times)` is shown with `times` marked

#### Scenario: Esc
- **WHEN** the hint is shown and the user presses Esc
- **THEN** it closes, and the text and the cursor are as they were

#### Scenario: Outside a call
- **WHEN** the hint is shown and the cursor moves to a line with no call
- **THEN** it closes

### Requirement: Finding all uses of a name

Search, Find All Uses, on Shift+F12, SHALL list the definition and every use of the name under the cursor, in all files
of the program, in the Find Results tab at the bottom. Each SHALL be shown with its file, its line number and the text
of its line, and a click SHALL go to it. The list SHALL hold only uses of that name, not equal words in strings,
comments or other scopes.

#### Scenario: Uses in two files
- **WHEN** the cursor is on `greet`, which is used in `game.bas` and `turn.bm`, and the user presses Shift+F12
- **THEN** Find Results lists its definition and its uses in both files

#### Scenario: Going to a use
- **WHEN** the user clicks the use in `turn.bm`
- **THEN** `turn.bm` is in front with the cursor on it

#### Scenario: Not a name
- **WHEN** the cursor is on `PRINT` and the user presses Shift+F12
- **THEN** the status line says that no uses were found, and no panel opens

### Requirement: A save runs the whole check

Saving a file SHALL ask the language server for its whole check of the program, whose errors SHALL be shown as those
found while typing are.

#### Scenario: An error only the whole check finds
- **WHEN** the user types `ENUM Hue` in a file with no `$EXTENSIONS` line and saves it
- **THEN** the error is underlined and is in the status line, with no build
