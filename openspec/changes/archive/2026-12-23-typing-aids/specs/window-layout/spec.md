# Spec Delta

## MODIFIED Requirements

### Requirement: The Edit menu acts on the code

The Edit menu SHALL hold Undo, Redo, Cut, Copy, Paste, Select All, Comment or Uncomment, Rename, Quick Fix, Format This
File and Parameter Hint, and each SHALL act on the editor as its key does.

#### Scenario: Undo from the menu
- **WHEN** the user types `X` in the editor and chooses Undo in the Edit menu
- **THEN** the `X` is gone
