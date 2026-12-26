# program-files Specification

## Purpose

New, open and save, and where a program lives before it is saved, so that a beginner can run a program
without first choosing a folder.

## Requirements

### Requirement: A new program can run before it is saved

The IDE SHALL start with a short program when it has no session to bring back, and Ctrl+N SHALL start an empty one
in a tab of its own. Until the user saves it, a new program SHALL be built from a file of its own in the temporary
folder, so that it can be checked and run. The title and the toolbar SHALL call it "Untitled".

#### Scenario: Run before saving
- **WHEN** the IDE has just started for the first time and the user presses F5
- **THEN** the program runs, and no dialog asks where to save it

#### Scenario: New beside an open program
- **WHEN** `game.bas` is open with unsaved changes and the user presses Ctrl+N
- **THEN** an empty "Untitled" program is in front, and `game.bas` is open behind it with its changes

### Requirement: Save asks for a place the first time

Ctrl+S and the Save button SHALL ask where to save a program that has not been saved, offering the user's
Documents folder, and SHALL then write to that file on each later save without asking.

#### Scenario: The first save
- **WHEN** the user presses Ctrl+S on an untitled program and picks `hello.bas`
- **THEN** the program is written to `hello.bas`, and the title shows `hello.bas`

#### Scenario: A later save
- **WHEN** the user changes the program and presses Ctrl+S again
- **THEN** it is written to `hello.bas` with no dialog

### Requirement: Open shows a program

Ctrl+O and the Open button SHALL ask for a file, show its text in a tab of its own and make it the program that Run
builds and Save writes. It SHALL take the place of the program the IDE started with when that was never changed.

#### Scenario: Open a program
- **WHEN** the user opens `game.bas`
- **THEN** the editor shows its text, the title shows `game.bas`, and F5 builds `game.bas`

#### Scenario: The first file opened
- **WHEN** the IDE has started for the first time and the user opens `game.bas` without typing anything
- **THEN** `game.bas` is the only open file

### Requirement: Save As writes the program to a new place

Save As in the File menu SHALL always ask where to save, offering the program's own folder, or the Documents
folder for a program never saved. After it, Run SHALL build the new file, Save SHALL write to it, and the
title SHALL show its name. The old file SHALL be left as it was.

#### Scenario: Save As a second name
- **WHEN** the program is `hello.bas` and the user chooses Save As and picks `hello2.bas`
- **THEN** the program is written to `hello2.bas`, the title shows `hello2.bas`, and `hello.bas` is unchanged

### Requirement: A name without an extension gets one

When the user names a new file without an extension, in Save As or at the first save, the IDE SHALL add the extension
that the file has, `.bas` for a program never saved. When a file with that name exists, the IDE SHALL save nothing and
say so in the status line.

#### Scenario: A new program
- **WHEN** the user saves an "Untitled" program and types `hello` in the dialog
- **THEN** it is written to `hello.bas`, and F5 builds `hello.bas`

#### Scenario: An include file
- **WHEN** the file is `turn.bm` and the user chooses Save As and types `turn2`
- **THEN** it is written to `turn2.bm`

#### Scenario: The name is taken
- **WHEN** `hello.bas` exists and the user types `hello` in the dialog
- **THEN** `hello.bas` is unchanged, and the status line says that it exists already

### Requirement: Exit closes the IDE

Exit in the File menu SHALL close the IDE as the window's close button does, and keep unsaved work as it does.

#### Scenario: Exit
- **WHEN** the user chooses Exit in the File menu
- **THEN** the window closes and the language server stops

#### Scenario: Exit with unsaved changes
- **WHEN** `game.bas` has unsaved changes and the user chooses Exit
- **THEN** the window closes with no question, and the next start shows the changes

### Requirement: Save All writes every changed file

Save All in the File menu SHALL save each named file with unsaved changes. It SHALL not ask where to save a program
never saved.

#### Scenario: Two changed files and a new program
- **WHEN** `game.bas` and `turn.bm` have unsaved changes, an "Untitled" program is open, and the user chooses Save All
- **THEN** both files are written, no dialog opens, and the "Untitled" program is as it was

### Requirement: Recent programs

Open Recent in the File menu SHALL list the last ten files the user opened or saved under a name, newest first, each
with its folder. Choosing one SHALL open it. One that no longer exists SHALL be taken off the list when chosen, and
the status line SHALL say so.

#### Scenario: Open a recent program
- **WHEN** the user opened `game.bas` yesterday, starts the IDE and chooses it in Open Recent
- **THEN** `game.bas` is open in front

#### Scenario: A recent program that is gone
- **WHEN** `old.bas` was deleted and the user chooses it in Open Recent
- **THEN** the status line says that `old.bas` is gone, and it is no longer in the list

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
