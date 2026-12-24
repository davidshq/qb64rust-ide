# Spec Delta

## MODIFIED Requirements

### Requirement: Completion, hover and go to definition

The IDE SHALL ask the language server for completion as a name is typed, for a hover when the pointer rests on
a word, and for the definition when the user asks for it, and SHALL show what the server answers. No list SHALL be
shown once the word typed is itself one of the names, unless it is a snippet's word too.

#### Scenario: Completion of a SUB of the program
- **WHEN** the program has `SUB Greet` and the user types `Gre` on another line
- **THEN** a list that holds `Greet` is shown

#### Scenario: Enter after a whole word
- **WHEN** the user types `IF x THEN` and presses Enter
- **THEN** the cursor is in a new line

#### Scenario: Hover of a built-in word
- **WHEN** the pointer rests on `PRINT`
- **THEN** the server's hover for `PRINT` is shown
