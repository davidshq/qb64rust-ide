# Spec Delta

## MODIFIED Requirements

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
Watch only while a program runs with the debugger. Problems, Output and Find Results SHALL open only at the bottom. SUBs,
Breakpoints and Call Stack SHALL open only on the left, and Call Stack SHALL be a tab only while a program runs with the
debugger.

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

## ADDED Requirements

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
