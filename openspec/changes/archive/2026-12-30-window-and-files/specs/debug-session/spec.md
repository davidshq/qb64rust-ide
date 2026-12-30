# Spec Delta

## MODIFIED Requirements

### Requirement: The call stack

While the program is stopped, the Run and Debug view SHALL list the SUBs and FUNCTIONs that run, the
innermost first, each with its file and line. A click on one SHALL show its line and its variables.

#### Scenario: The caller
- **WHEN** the program is stopped in `SUB show`, called from line 3, and the user clicks "Main module" in the list
- **THEN** line 3 is in view, marked as a call that has not returned, and Variables shows the main module's
