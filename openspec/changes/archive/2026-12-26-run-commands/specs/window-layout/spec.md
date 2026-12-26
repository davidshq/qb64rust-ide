# Spec Delta

## MODIFIED Requirements

### Requirement: The toolbar holds the daily commands

The toolbar SHALL hold Run, New, Open, Save and Help, each with a word on it, and the program's name, and Stop while a
program that the IDE started runs. A command on the toolbar SHALL also be in a menu.

#### Scenario: The toolbar at the first start
- **WHEN** the IDE starts
- **THEN** the toolbar shows Run, New, Open, Save and Help, and the name "Untitled"

#### Scenario: While a program runs
- **WHEN** the user presses F5 and the program starts
- **THEN** the toolbar shows Stop, until the program ends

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
