# Spec Delta

## MODIFIED Requirements

### Requirement: Colors

The IDE SHALL show the words of the language, functions, names of types, strings, numbers, comments and metacommands in
colors of their own. What each word is SHALL come from the language server. Without the server, or with one that does
not say it, the code SHALL have no colors.

#### Scenario: A line with each kind
- **WHEN** the program holds `PRINT "Hi"; 42 ' greet`
- **THEN** `PRINT`, `"Hi"`, `42` and `' greet` are each drawn in their kind's color

#### Scenario: The program's own SUB
- **WHEN** the program has a SUB `Show` and calls it
- **THEN** both are drawn in the color of functions, and a variable is drawn in the color of plain text

## ADDED Requirements

### Requirement: The selection grows to what is around it

Expand Selection (Shift+Alt+Right) SHALL select the next larger part of the program around the cursor or the selection:
the word, the expression, the statement, the statements of the block, the block with its first and last line, and at last
the file. Shrink Selection (Shift+Alt+Left) SHALL take the last step back.

#### Scenario: Step by step
- **WHEN** the cursor is at the `a` of `x = a + b` and the user expands the selection four times
- **THEN** the selection is `a`, then `a + b`, then `x = a + b`, then the whole file

#### Scenario: Back again
- **WHEN** the user then shrinks the selection four times
- **THEN** each step is taken back, and the cursor is where it was

#### Scenario: A selection by hand
- **WHEN** the user expands the selection, then changes it with Shift+Right, then shrinks it
- **THEN** it stays as the user made it
