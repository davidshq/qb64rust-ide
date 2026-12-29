# Spec Delta

## MODIFIED Requirements

### Requirement: Three panels with one job each

Around the code the window SHALL have a right panel for what is read beside the code, a bottom panel for lists
and the program's output, and a left panel for moving around the program. Help, History, Settings, Variables and Watch
SHALL open only on the right, as tabs of that panel. Settings SHALL be a tab only while it is in front, and Variables and
Watch only while a program runs with the debugger. Problems, Output and Find Results SHALL open only at the bottom. Files,
SUBs, Breakpoints and Call Stack SHALL open only on the left, and Call Stack SHALL be a tab only while a program runs with
the debugger.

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

#### Scenario: Files and SUBs
- **WHEN** SUBs is open on the left and the user presses Ctrl+Shift+E
- **THEN** the left panel shows Files, and its SUBs tab is still there

### Requirement: The Search menu finds and goes to places

The Search menu SHALL hold Find, Replace, Find in Files, Find All Uses, Go to Line, Go Back and Go Forward. Find in Files
SHALL act on the folder, and the others on the code, each as its key does.

#### Scenario: Find from the menu
- **WHEN** the user chooses Find in the Search menu
- **THEN** the editor's find bar opens, as with Ctrl+F

#### Scenario: Find in Files from the menu
- **WHEN** the user chooses Find in Files in the Search menu
- **THEN** the Find Results tab opens with the keys in its search box, as with Ctrl+Shift+F

## ADDED Requirements

### Requirement: The menus hold the commands of a folder

The File menu SHALL hold Open Folder and Close Folder, and Close Folder SHALL be off while no folder is opened. The View
menu SHALL hold Files.

#### Scenario: No folder opened
- **WHEN** the user opens the File menu and has opened no folder
- **THEN** it lists Open Folder, and Close Folder is off
