# Spec Delta

## MODIFIED Requirements

### Requirement: The Edit menu acts on the code

The Edit menu SHALL hold Undo, Redo, Cut, Copy, Paste, Select All, Rename, Quick Fix, Format This File and Parameter
Hint, and each SHALL act on the editor as its key does.

#### Scenario: Undo from the menu
- **WHEN** the user types `X` in the editor and chooses Undo in the Edit menu
- **THEN** the `X` is gone

### Requirement: Three panels with one job each

Around the code the window SHALL have a right panel for what is read beside the code, a bottom panel for lists
and the program's output, and a left panel for moving around the program. Help and History SHALL open only on the
right, as tabs of that panel; Problems, Output and Find Results SHALL open only at the bottom; SUBs SHALL open only on
the left.

#### Scenario: The first start
- **WHEN** the IDE starts
- **THEN** only the menu bar, the toolbar, the code and the status line are shown, and no panel is open

#### Scenario: Help and Problems together
- **WHEN** a build has failed and the user presses F1 on `PRINT`
- **THEN** Problems is open at the bottom and Help on the right, and the code is between them

#### Scenario: Help and History
- **WHEN** History is open on the right and the user presses F1 on `PRINT`
- **THEN** the right panel shows Help, and its History tab still has the list

### Requirement: The Search menu finds and goes to places

The Search menu SHALL hold Find, Replace, Find All Uses, Go to Line, Go Back and Go Forward, each acting on the code as
its key does.

#### Scenario: Find from the menu
- **WHEN** the user chooses Find in the Search menu
- **THEN** the editor's find bar opens, as with Ctrl+F
