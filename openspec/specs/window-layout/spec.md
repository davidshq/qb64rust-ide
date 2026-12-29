# window-layout Specification

## Purpose

The frame of the window: a menu bar with every command, a short toolbar, and three panels around the code, each
with one kind of content, so that each later feature has one place to go.

## Requirements

### Requirement: The menu bar holds every command

The window SHALL have a menu bar with the menus File, Edit, Search, View, Run, Debug and Help. Every command the window
has SHALL be in one of these menus, and each item that has a key SHALL show it. A menu SHALL not be shown before it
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

#### Scenario: The debugger's keys
- **WHEN** the user opens the Debug menu
- **THEN** it lists Step Over with F10, Step Into with F11, Step Out with Shift+F11, Run to the Cursor with Ctrl+F10 and
  Breakpoint on This Line with F9

### Requirement: The Edit menu acts on the code

The Edit menu SHALL hold Undo, Redo, Cut, Copy, Paste, Select All, Expand Selection, Shrink Selection, Comment or
Uncomment, Rename, Quick Fix, Format This File and Parameter Hint, and each SHALL act on the editor as its key does.

#### Scenario: Undo from the menu
- **WHEN** the user types `X` in the editor and chooses Undo in the Edit menu
- **THEN** the `X` is gone

### Requirement: The toolbar holds the daily commands

The toolbar SHALL hold Run, New, Open, Save and Help, each with a word on it, and the program's name, and Stop while a
program that the IDE started runs. While a program runs with the debugger, it SHALL hold Pause too. While the program is
stopped by the debugger, Continue, Step, Into, Out and Stop SHALL take the place of Run, New and Open. A step that ends
quickly SHALL not change the toolbar. A command on the toolbar SHALL also be in a menu.

#### Scenario: The toolbar at the first start
- **WHEN** the IDE starts
- **THEN** the toolbar shows Run, New, Open, Save and Help, and the name "Untitled"

#### Scenario: While a program runs
- **WHEN** the user presses F5 and the program starts
- **THEN** the toolbar shows Stop, until the program ends

#### Scenario: While a program is stopped
- **WHEN** the program stops at a breakpoint
- **THEN** the toolbar shows Continue, Step, Into, Out, Stop, Save and Help, and shows Run, New and Open again when the
  program goes on

#### Scenario: Steps in a row
- **WHEN** the user presses F10 five times and each step ends at once
- **THEN** the toolbar's buttons stay the same all the time

### Requirement: Three panels with one job each

Around the code the window SHALL have a right panel for what is read beside the code, a bottom panel for lists
and the program's output, and a left panel for moving around the program. Help, History, Settings, Variables and Watch
SHALL open only on the right, as tabs of that panel. Settings SHALL be a tab only while it is in front, and Variables and
Watch only while a program runs with the debugger. Problems, Output and Find Results SHALL open only at the bottom. Files,
SUBs, Breakpoints and Call Stack SHALL open only on the left, and Call Stack SHALL be a tab only while a program runs with
the debugger.

#### Scenario: The first start
- **WHEN** the IDE starts
- **THEN** the menu bar, the toolbar, the left panel on its Files tab, the code and the status line are shown, and the
  other two panels are closed

#### Scenario: Help and Problems together
- **WHEN** a build has failed and the user presses F1 on `PRINT`
- **THEN** Problems is open at the bottom and Help on the right, and the code is between them

#### Scenario: Help and History
- **WHEN** History is open on the right and the user presses F1 on `PRINT`
- **THEN** the right panel shows Help, and its History tab still has the list

#### Scenario: The settings close
- **WHEN** the settings are open and the user presses F1 on `PRINT`
- **THEN** the right panel shows Help, and has the tabs Help and History only

#### Scenario: Files and SUBs
- **WHEN** SUBs is open on the left and the user presses Ctrl+Shift+E
- **THEN** the left panel shows Files, and its SUBs tab is still there

### Requirement: A panel opens when it is used

The left panel SHALL be open on its Files tab at a start, unless it was closed when the IDE was last closed. A panel
SHALL also open when one of its tabs is first given something to show or is chosen in the View menu. It SHALL not open on
its own for any other reason. A build's text alone SHALL not open Output; a program's console SHALL. A left panel that
only the debugger opened SHALL count as closed.

#### Scenario: The files are there at a start
- **WHEN** the IDE starts with `cws.bas` of the last session in front
- **THEN** the left panel shows the folder of `cws.bas`, and the keys go to the code

#### Scenario: A closed Files panel stays closed
- **WHEN** the user closes the left panel, closes the IDE and starts it again
- **THEN** the left panel is closed, until the user opens it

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

A panel resized by the user SHALL open at that size again the next time it opens, after a restart of the IDE too.

#### Scenario: Help reopened
- **WHEN** the user widens the Help panel, closes it and presses F1 again
- **THEN** it opens at the width the user gave it

#### Scenario: After a restart
- **WHEN** the user widens the Help panel, closes the IDE, starts it again and presses F1
- **THEN** Help was closed at the start, and opens at the width the user gave it

### Requirement: The Search menu finds and goes to places

The Search menu SHALL hold Find, Replace, Find in Files, Find All Uses, Go to Line, Go Back and Go Forward. Find in Files
SHALL act on the folder, and the others on the code, each as its key does.

#### Scenario: Find from the menu
- **WHEN** the user chooses Find in the Search menu
- **THEN** the editor's find bar opens, as with Ctrl+F

#### Scenario: Find in Files from the menu
- **WHEN** the user chooses Find in Files in the Search menu
- **THEN** the Find Results tab opens with the keys in its search box, as with Ctrl+Shift+F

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

### Requirement: The debugger's panels come and go with the stop

The first stop of a program SHALL open Variables on the right and Call Stack on the left. A panel that the user closes
SHALL stay closed at the program's later stops. When the program ends, a side panel with one of the debugger's tabs in
front SHALL be as it was before that first stop, and any other SHALL stay as it is.

#### Scenario: Help was open
- **WHEN** Help is open on the right and no panel on the left, and the program stops, then ends
- **THEN** Variables and Call Stack are shown at the stop, and after the end Help is open on the right and the left panel
  is closed

#### Scenario: History opened at a stop
- **WHEN** Help was open before the first stop, the user opens History at a stop, and the program ends
- **THEN** the right panel still shows History, and no longer has the tabs Variables and Watch

#### Scenario: Closed by the user
- **WHEN** the user closes the left panel at a stop and presses F10
- **THEN** the left panel stays closed

#### Scenario: Help at a stop
- **WHEN** the program is stopped and the user presses F1 on `PRINT`
- **THEN** the right panel shows Help, and its Variables and Watch tabs are still there

### Requirement: The menus hold the commands of a folder

The File menu SHALL hold Open Folder and Close Folder, and Close Folder SHALL be off while no folder is opened. The View
menu SHALL hold Files.

#### Scenario: No folder opened
- **WHEN** the user opens the File menu and has opened no folder
- **THEN** it lists Open Folder, and Close Folder is off
