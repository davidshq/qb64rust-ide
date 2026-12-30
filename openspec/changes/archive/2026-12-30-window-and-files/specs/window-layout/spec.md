# Spec Delta

## MODIFIED Requirements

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

### Requirement: The Search menu finds and goes to places

The Search menu SHALL hold Find, Replace, Find in Files, Find All Uses, Find a File, Go to Line, Go Back and Go Forward.
Find in Files and Find a File SHALL act on the folder, and the others on the code, each as its key does.

#### Scenario: Find from the menu
- **WHEN** the user chooses Find in the Search menu
- **THEN** the editor's find bar opens, as with Ctrl+F

#### Scenario: Find in Files from the menu
- **WHEN** the user chooses Find in Files in the Search menu
- **THEN** the Search view opens with the keys in its search box, as with Ctrl+Shift+F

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

## ADDED Requirements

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
