# window-layout Specification

## Purpose

The frame of the window: a menu bar with every command, a short toolbar, and three panels around the code, each
with one kind of content, so that each later feature has one place to go.

## Requirements

### Requirement: The menu bar holds every command

The window SHALL have a menu bar with the menus File, Edit, View, Run and Help. Every command the window has
SHALL be in one of these menus, and each item that has a key SHALL show it. A menu SHALL not be shown before it
holds a command.

#### Scenario: Run from the menu
- **WHEN** the user opens the Run menu and chooses Run
- **THEN** the program is built and started, as with F5

#### Scenario: The keys are shown
- **WHEN** the user opens the File menu
- **THEN** it lists New with Ctrl+N, Open with Ctrl+O, Save with Ctrl+S, Save As, and Exit

#### Scenario: Help on the word from the menu
- **WHEN** the cursor is in `PRINT` and the user chooses Help on the word in the Help menu
- **THEN** the right panel shows the reference's page of `PRINT`, as with F1

### Requirement: The Edit menu acts on the code

The Edit menu SHALL hold Undo, Redo, Cut, Copy, Paste, Select All, Find and Replace, and each SHALL act on the
editor as its key does.

#### Scenario: Undo from the menu
- **WHEN** the user types `X` in the editor and chooses Undo in the Edit menu
- **THEN** the `X` is gone

### Requirement: The toolbar holds the daily commands

The toolbar SHALL hold Run, New, Open, Save and Help, each with a word on it, and the program's name. A command
on the toolbar SHALL also be in a menu.

#### Scenario: The toolbar at the first start
- **WHEN** the IDE starts
- **THEN** the toolbar shows Run, New, Open, Save and Help, and the name "Untitled"

### Requirement: Three panels with one job each

Around the code the window SHALL have a right panel for what is read beside the code, a bottom panel for lists
and the program's output, and a left panel for moving around the program. Help SHALL open only on the right;
Problems and Output SHALL open only at the bottom.

#### Scenario: The first start
- **WHEN** the IDE starts
- **THEN** only the menu bar, the toolbar, the code and the status line are shown, and no panel is open

#### Scenario: Help and Problems together
- **WHEN** a build has failed and the user presses F1 on `PRINT`
- **THEN** Problems is open at the bottom and Help on the right, and the code is between them

### Requirement: A panel opens when it is used

A panel SHALL open when one of its tabs is first given something to show or is chosen in the View menu. It SHALL
not open on its own for any other reason.

#### Scenario: A failed build opens Problems
- **WHEN** no panel is open and a build fails
- **THEN** the bottom panel opens on its Problems tab

#### Scenario: A clean build does not open a panel
- **WHEN** no panel is open and a build succeeds with no warning
- **THEN** no panel opens

#### Scenario: Output from the View menu
- **WHEN** the user chooses Output in the View menu
- **THEN** the bottom panel opens on its Output tab

### Requirement: A panel closes with its ✕ or with Esc

Each panel SHALL have a ✕ that closes it. Esc SHALL close the panel that has the keyboard focus and return the
focus to the code. Closing a panel SHALL change nothing in the others or in the code.

#### Scenario: Esc closes Help
- **WHEN** the focus is in the Help panel and the user presses Esc
- **THEN** the Help panel closes, the cursor is back in the code where it was, and the bottom panel is as it was

#### Scenario: Esc in the code
- **WHEN** the focus is in the code and the user presses Esc
- **THEN** no panel closes

### Requirement: A panel keeps its size

A panel resized by the user SHALL open at that size again the next time it opens, while the IDE runs.

#### Scenario: Help reopened
- **WHEN** the user widens the Help panel, closes it and presses F1 again
- **THEN** it opens at the width the user gave it
