# Spec Delta

## ADDED Requirements

### Requirement: A scratch program is always there

Scratch Program in the File menu SHALL open one program that the IDE keeps in its own folder, under the name "Scratch".
The IDE SHALL save it by itself, so that closing it never asks. It SHALL not be listed in Open Recent. Save As SHALL make
it a file of the user's, which no longer saves itself. When another program changed the file, the IDE SHALL not write
over that change by itself.

#### Scenario: Trying something out
- **WHEN** the user chooses Scratch Program, types `PRINT 7` and closes the tab
- **THEN** nothing is asked, and Scratch Program shows `PRINT 7` again, after a restart of the IDE too

#### Scenario: Keeping it
- **WHEN** the user chooses Save As in the scratch program and names `kept.bas`
- **THEN** the tab is `kept.bas`, and later changes to it are unsaved until the user saves
