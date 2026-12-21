# program-files Specification

## Purpose

New, open and save, and where a program lives before it is saved, so that a beginner can run a program
without first choosing a folder.

## Requirements

### Requirement: A new program can run before it is saved

The IDE SHALL start with a short program, and Ctrl+N SHALL start an empty one. Until the user saves it, a new
program SHALL live in a file of its own in the temporary folder, so that it can be checked and run. The title
and the toolbar SHALL call it "Untitled".

#### Scenario: Run before saving
- **WHEN** the IDE has just started and the user presses F5
- **THEN** the program runs, and no dialog asks where to save it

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

Ctrl+O and the Open button SHALL ask for a file, show its text in the editor and make it the program that Run
builds and Save writes.

#### Scenario: Open a program
- **WHEN** the user opens `game.bas`
- **THEN** the editor shows its text, the title shows `game.bas`, and F5 builds `game.bas`
