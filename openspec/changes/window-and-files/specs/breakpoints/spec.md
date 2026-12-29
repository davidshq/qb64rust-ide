# Spec Delta

## MODIFIED Requirements

### Requirement: Breakpoints are listed

The Run and Debug view, which View, Run and Debug opens, SHALL list the breakpoints of every file with the file, the
line and its text. A click SHALL go to the line, and each row SHALL have a ✕ that removes it. Remove All Breakpoints in
the Debug menu SHALL remove all of them.

#### Scenario: A breakpoint of a closed file
- **WHEN** `turn.bm` has a breakpoint on line 88, is not open, and the user clicks it in the list
- **THEN** `turn.bm` opens with the cursor on line 88
