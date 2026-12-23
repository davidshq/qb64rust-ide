# Spec Delta

## ADDED Requirements

### Requirement: The Search menu finds and goes to places

The Search menu SHALL hold Find, Replace, Go to Line, Go Back and Go Forward, each acting on the code as its key
does.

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

## MODIFIED Requirements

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

The Edit menu SHALL hold Undo, Redo, Cut, Copy, Paste and Select All, and each SHALL act on the editor as its key
does.

#### Scenario: Undo from the menu
- **WHEN** the user types `X` in the editor and chooses Undo in the Edit menu
- **THEN** the `X` is gone

### Requirement: Three panels with one job each

Around the code the window SHALL have a right panel for what is read beside the code, a bottom panel for lists
and the program's output, and a left panel for moving around the program. Help and History SHALL open only on the
right, as tabs of that panel; Problems and Output SHALL open only at the bottom.

#### Scenario: The first start
- **WHEN** the IDE starts
- **THEN** only the menu bar, the toolbar, the code and the status line are shown, and no panel is open

#### Scenario: Help and Problems together
- **WHEN** a build has failed and the user presses F1 on `PRINT`
- **THEN** Problems is open at the bottom and Help on the right, and the code is between them

#### Scenario: Help and History
- **WHEN** History is open on the right and the user presses F1 on `PRINT`
- **THEN** the right panel shows Help, and its History tab still has the list

### Requirement: A panel keeps its size

A panel resized by the user SHALL open at that size again the next time it opens, after a restart of the IDE too. A
start SHALL not open a panel.

#### Scenario: Help reopened
- **WHEN** the user widens the Help panel, closes it and presses F1 again
- **THEN** it opens at the width the user gave it

#### Scenario: After a restart
- **WHEN** the user widens the Help panel, closes the IDE, starts it again and presses F1
- **THEN** no panel was open at the start, and Help opens at the width the user gave it
