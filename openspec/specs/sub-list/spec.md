# sub-list Specification

## Purpose
The SUBs and FUNCTIONs of the open programs in one list, so that a person finds and reaches one in a large program
without scrolling for it.

## Requirements

### Requirement: The SUBs list

View, SUBs, on Ctrl+Shift+O, SHALL open the left panel with every SUB and FUNCTION of the programs that have an open
file, their include files among them. They SHALL stand under the name of their file, in the order they have in it. The
main file of the program in front SHALL come first. The list SHALL follow the code as it is typed.

#### Scenario: A program of two files
- **WHEN** `game.bas` holds `SUB greet` and includes `turn.bm`, which holds `FUNCTION total` and is not open, and the
  user presses Ctrl+Shift+O
- **THEN** the left panel lists `SUB greet` under `game.bas` and `FUNCTION total` under `turn.bm`

#### Scenario: A new SUB
- **WHEN** the list is open and the user types a new SUB
- **THEN** it appears in the list with no other command

#### Scenario: No SUBs
- **WHEN** the program has no SUB or FUNCTION
- **THEN** the panel says so

### Requirement: Going to a SUB

A click on a SUB or FUNCTION in the list SHALL go to its first line, opening its file if needed, and Go Back SHALL
return. The panel SHALL stay open.

#### Scenario: A SUB in a file that is not open
- **WHEN** the user clicks `FUNCTION total` of `turn.bm`, which is not open
- **THEN** `turn.bm` is in front with the cursor on `total`, and Alt+Left goes back

### Requirement: Finding a SUB by typing

The list SHALL have a box that takes the keys when the list is opened by its command. Only names that contain what is
typed, in any letter case, SHALL be shown. Enter SHALL go to the first of them.

#### Scenario: Typing part of a name
- **WHEN** the user presses Ctrl+Shift+O, types `tot` and presses Enter
- **THEN** the cursor is on `FUNCTION total`
