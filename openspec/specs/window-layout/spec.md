# window-layout Specification

## Purpose

The frame of the window: a menu bar with every command, a short toolbar, and three panels around the code, each
with one kind of content, so that each later feature has one place to go.

## Requirements

### Requirement: The menu bar holds every command

The window SHALL have a menu bar with the menus File, Edit, Search, View, Run and Help. Every command the window has
SHALL be in one of these menus, and each item that has a key SHALL show it. A menu SHALL not be shown before it
holds a command.

#### Scenario: Run from the menu
- **WHEN** the user opens the Run menu and chooses Run
- **THEN** the program is built and started, as with F5

#### Scenario: The keys are shown
- **WHEN** the user opens the File menu
- **THEN** it lists New with Ctrl+N, Open with Ctrl+O, Save with Ctrl+S, Save As, Close Tab with Ctrl+W, and Exit

#### Scenario: Help on the word from the menu
- **WHEN** the cursor is in `PRINT` and the user chooses Help on the word in the Help menu
- **THEN** the right panel shows the reference's page of `PRINT`, as with F1

### Requirement: The Edit menu acts on the code

The Edit menu SHALL hold Undo, Redo, Cut, Copy, Paste, Select All, Expand Selection, Shrink Selection, Comment or
Uncomment, Rename, Quick Fix, Format This File and Parameter Hint, and each SHALL act on the editor as its key does.

#### Scenario: Undo from the menu
- **WHEN** the user types `X` in the editor and chooses Undo in the Edit menu
- **THEN** the `X` is gone

### Requirement: The toolbar holds the daily commands

The toolbar SHALL hold Run, New, Open, Save and Help, each with a word on it, and the program's name, and Stop while a
program that the IDE started runs. A command on the toolbar SHALL also be in a menu.

#### Scenario: The toolbar at the first start
- **WHEN** the IDE starts
- **THEN** the toolbar shows Run, New, Open, Save and Help, and the name "Untitled"

#### Scenario: While a program runs
- **WHEN** the user presses F5 and the program starts
- **THEN** the toolbar shows Stop, until the program ends

### Requirement: Three panels with one job each

Around the code the window SHALL have a right panel for what is read beside the code, a bottom panel for lists
and the program's output, and a left panel for moving around the program. Help, History and Settings SHALL open only on
the right, as tabs of that panel, and Settings SHALL be a tab only while it is in front. Problems, Output and Find
Results SHALL open only at the bottom; SUBs SHALL open only on the left.

#### Scenario: The first start
- **WHEN** the IDE starts
- **THEN** only the menu bar, the toolbar, the code and the status line are shown, and no panel is open

#### Scenario: Help and Problems together
- **WHEN** a build has failed and the user presses F1 on `PRINT`
- **THEN** Problems is open at the bottom and Help on the right, and the code is between them

#### Scenario: Help and History
- **WHEN** History is open on the right and the user presses F1 on `PRINT`
- **THEN** the right panel shows Help, and its History tab still has the list

#### Scenario: The settings close
- **WHEN** the settings are open and the user presses F1 on `PRINT`
- **THEN** the right panel shows Help, and has the tabs Help and History only

### Requirement: A panel opens when it is used

A panel SHALL open when one of its tabs is first given something to show or is chosen in the View menu. It SHALL
not open on its own for any other reason. A build's text alone SHALL not open Output; a program's console SHALL.

#### Scenario: A failed build opens Problems
- **WHEN** no panel is open and a build fails
- **THEN** the bottom panel opens on its Problems tab

#### Scenario: A clean build does not open a panel
- **WHEN** no panel is open and a build succeeds with no warning
- **THEN** no panel opens

#### Scenario: A console program opens Output
- **WHEN** no panel is open and the user runs a program with `$CONSOLE:ONLY`
- **THEN** the bottom panel opens on its Output tab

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

A panel resized by the user SHALL open at that size again the next time it opens, after a restart of the IDE too. A
start SHALL not open a panel.

#### Scenario: Help reopened
- **WHEN** the user widens the Help panel, closes it and presses F1 again
- **THEN** it opens at the width the user gave it

#### Scenario: After a restart
- **WHEN** the user widens the Help panel, closes the IDE, starts it again and presses F1
- **THEN** no panel was open at the start, and Help opens at the width the user gave it

### Requirement: The Search menu finds and goes to places

The Search menu SHALL hold Find, Replace, Find All Uses, Go to Line, Go Back and Go Forward, each acting on the code as
its key does.

#### Scenario: Find from the menu
- **WHEN** the user chooses Find in the Search menu
- **THEN** the editor's find bar opens, as with Ctrl+F

### Requirement: The window fits its screen

At its first start the window SHALL lie wholly within the part of the screen that the taskbar leaves free, its title
bar, borders and status line included. On a screen with room for it, the area inside the frame SHALL be 1100 by 720
pixels.

#### Scenario: A small screen
- **WHEN** the IDE starts for the first time on a screen of 1214 by 651 pixels
- **THEN** the title bar and the status line are both in view above the taskbar

#### Scenario: A large screen
- **WHEN** the IDE starts for the first time on a screen of 1920 by 1080 pixels
- **THEN** the area inside the frame is 1100 by 720 pixels, in the middle of the screen
