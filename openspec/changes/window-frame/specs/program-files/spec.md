# Spec Delta

## ADDED Requirements

### Requirement: Save As writes the program to a new place

Save As in the File menu SHALL always ask where to save, offering the program's own folder, or the Documents
folder for a program never saved. After it, Run SHALL build the new file, Save SHALL write to it, and the
title SHALL show its name. The old file SHALL be left as it was.

#### Scenario: Save As a second name
- **WHEN** the program is `hello.bas` and the user chooses Save As and picks `hello2.bas`
- **THEN** the program is written to `hello2.bas`, the title shows `hello2.bas`, and `hello.bas` is unchanged

### Requirement: Exit closes the IDE

Exit in the File menu SHALL close the IDE as the window's close button does.

#### Scenario: Exit
- **WHEN** the user chooses Exit in the File menu
- **THEN** the window closes and the language server stops
