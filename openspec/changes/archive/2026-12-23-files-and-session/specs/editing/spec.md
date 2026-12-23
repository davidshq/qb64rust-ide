# Spec Delta

## ADDED Requirements

### Requirement: The status line is about the file in front

With several files open, "OK" or the first error in the status line SHALL be about the file in front, and SHALL
change when another tab comes to the front. Errors in the other open files SHALL be underlined in them.

#### Scenario: An error in the other file
- **WHEN** `turn.bm` has an error, `game.bas` has none, and the user goes from `turn.bm` to `game.bas`
- **THEN** the status line goes from the error to "OK"

### Requirement: A definition in another file opens it

Going to a definition that is in another file SHALL open that file in a tab, or bring its tab to the front, with the
cursor on the definition.

#### Scenario: A SUB in an include file
- **WHEN** the cursor is on a call of `Supply`, which `armies.bm` defines, and the user goes to its definition
- **THEN** `armies.bm` is in front with the cursor on `SUB Supply`
