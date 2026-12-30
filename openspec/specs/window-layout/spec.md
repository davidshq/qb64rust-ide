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

Around the code the window SHALL have a right panel for what is read beside the code, a bottom panel for lists and the
program's output, and a left panel for moving around the program. Help, History, Settings, Variables and Watch SHALL
open only on the right, as tabs of that panel. Settings SHALL be a tab only while it is in front, and Variables and
Watch only while a program runs with the debugger. Problems and Output SHALL open only at the bottom, as tabs of that
panel. The left panel SHALL show one view at a time: Files with its Outline, Search, or Run and Debug with the call
stack and the breakpoints.

#### Scenario: The first start
- **WHEN** the IDE starts
- **THEN** the menu bar, the toolbar, the column of icons, the left panel on its Files view, the code and the status
  line are shown, and the other two panels are closed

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
- **WHEN** the keys are in the box of the Outline and the user presses Ctrl+Shift+E
- **THEN** the keys are in the tree, and the Outline is still open below it

#### Scenario: Search and Files
- **WHEN** Search is open on the left with results and the user presses Ctrl+Shift+E
- **THEN** the left panel shows Files, and a click on the Search icon shows the results again

### Requirement: A panel opens when it is used

The left panel SHALL be open on its Files view at a start, unless it was closed when the IDE was last closed. A panel
SHALL also open when one of its tabs or views is first given something to show or is chosen in the View menu. It SHALL
not open on its own for any other reason. A build's text alone SHALL not open Output; a program's console SHALL. A left
panel that only the debugger opened SHALL count as closed.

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

The right and the bottom panel SHALL each have a ✕ that closes it. A click on the icon of the view that the left panel
shows SHALL close that panel. Esc SHALL close the panel that has the keyboard focus and return the
focus to the code. In the box Find a File and in the box for a file's name, Esc SHALL leave only the box, and the panel
SHALL stay open; from the box for a name the keys SHALL go back to the tree. Closing a panel SHALL change
nothing in the others or in the code.

#### Scenario: Esc closes Help
- **WHEN** the focus is in the Help panel and the user presses Esc
- **THEN** the Help panel closes, the cursor is back in the code where it was, and the bottom panel is as it was

#### Scenario: Esc in the code
- **WHEN** the focus is in the code and the user presses Esc
- **THEN** no panel closes

#### Scenario: The Files icon
- **WHEN** the left panel shows Files and the user clicks the Files icon, then clicks it again
- **THEN** the left panel closes, and opens again on Files with the same folders open

### Requirement: A panel keeps its size

A panel resized by the user SHALL open at that size again the next time it opens, after a restart of the IDE too.

#### Scenario: Help reopened
- **WHEN** the user widens the Help panel, closes it and presses F1 again
- **THEN** it opens at the width the user gave it

#### Scenario: After a restart
- **WHEN** the user widens the Help panel, closes the IDE, starts it again and presses F1
- **THEN** Help was closed at the start, and opens at the width the user gave it

### Requirement: The Search menu finds and goes to places

The Search menu SHALL hold Find, Replace, Find in Files, Find All Uses, Find a File, Go to Line, Go Back and Go Forward.
Find in Files and Find a File SHALL act on the folder, and the others on the code, each as its key does.

#### Scenario: Find from the menu
- **WHEN** the user chooses Find in the Search menu
- **THEN** the editor's find bar opens, as with Ctrl+F

#### Scenario: Find in Files from the menu
- **WHEN** the user chooses Find in Files in the Search menu
- **THEN** the Search view opens with the keys in its search box, as with Ctrl+Shift+F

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

The first stop of a program SHALL open Variables on the right and the Run and Debug view on the left. A panel that the
user closes SHALL stay closed at the program's later stops. When the program ends, a side panel with one of the
debugger's tabs or the Run and Debug view in front SHALL be as it was before that first stop, and any other SHALL stay
as it is.

#### Scenario: Help was open
- **WHEN** Help is open on the right and no panel on the left, and the program stops, then ends
- **THEN** Variables and the call stack are shown at the stop, and after the end Help is open on the right and the left
  panel is closed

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
menu SHALL hold Files, Outline, Search, and Run and Debug.

#### Scenario: No folder opened
- **WHEN** the user opens the File menu and has opened no folder
- **THEN** it lists Open Folder, and Close Folder is off

### Requirement: Icons choose the view at the left

At the left edge a column of icons SHALL hold Files, Search, and Run and Debug, and at its foot Help and Settings. A
click SHALL open the left panel on that view, or Help or the settings at the right. The icon of the view shown SHALL be
marked. Each icon SHALL show its name and its key under the mouse. The column SHALL stay while the left panel is closed.
The Files icon SHALL show how many open files have unsaved changes, and nothing at none.

#### Scenario: Search from its icon
- **WHEN** the left panel shows Files and the user clicks the Search icon
- **THEN** the left panel shows the Search view, and the Search icon is marked instead of the Files icon

#### Scenario: Help from its icon
- **WHEN** the user clicks the Help icon
- **THEN** Help opens at the right, and the left panel is as it was

#### Scenario: Two unsaved files
- **WHEN** two open files have unsaved changes
- **THEN** the Files icon shows 2, and shows nothing after Save All

### Requirement: The toolbar can be hidden

Toolbar in the View menu SHALL hide the toolbar and show it again, with a tick while it is shown. A right-click on the
toolbar SHALL offer to hide it. The toolbar SHALL be shown at the first start, and SHALL be as the user left it at each
later one. While it is hidden, a Run button SHALL stand at the right of the tabs, and what the toolbar would show in its
place while a program runs or is stopped.

#### Scenario: Hidden
- **WHEN** the user chooses Toolbar in the View menu
- **THEN** the toolbar is gone, a Run button is at the right of the tabs, and F5 and the menus work as before

#### Scenario: Stopped with the toolbar hidden
- **WHEN** the toolbar is hidden and the program stops at a breakpoint
- **THEN** Continue, Step, Into, Out and Stop are at the right of the tabs

#### Scenario: The next start
- **WHEN** the user hides the toolbar, closes the IDE and starts it again
- **THEN** the toolbar is hidden

### Requirement: Run says what it builds while the toolbar is hidden

While the toolbar is hidden, the tooltip of the Run button at the right of the tabs SHALL show the name of the program
that Run builds, and its command line.

#### Scenario: An include file in front
- **WHEN** the toolbar is hidden, `turn.bm` is in front, `game.bas` includes it and has the command line `/level 3`, and
  the mouse is over the Run button
- **THEN** the tooltip shows `game.bas /level 3`

### Requirement: The path of the file stands above the code

Above the code SHALL stand the folders from the folder of the Files view to the file in front, the file's name, and the
SUB or FUNCTION that the cursor is in. A click on a folder or on the file SHALL show it in the Files view. A click on
the SUB SHALL go to its first line. A file outside that folder SHALL be shown with its own folder's name.

#### Scenario: In a SUB
- **WHEN** the cursor is in `FUNCTION railroad_capacity` of `rules\railroad.bm`
- **THEN** the line above the code reads `rules › railroad.bm › railroad_capacity`

#### Scenario: Between two SUBs
- **WHEN** the user moves the cursor out of every SUB
- **THEN** the line reads `rules › railroad.bm`

### Requirement: The status line shows where things stand

The status line SHALL show the Git branch of the folder shown, how many errors and warnings the open programs have, the
message that it shows today, the cursor's line and column, and the encoding. With no Git, or a folder that is not in a
repository, it SHALL show no branch. A click on the count SHALL go to the first error, and a click on the line and
column SHALL ask for a line as Go to Line does.

#### Scenario: An error in the program
- **WHEN** the branch is `modules-trial` and line 74 lacks a `)`
- **THEN** the status line shows `modules-trial`, 1 error, 0 warnings, what is wrong in line 74, and the cursor's line
  and column

#### Scenario: Plain text
- **WHEN** `notes.txt` is in front
- **THEN** the line and column of its cursor are shown
