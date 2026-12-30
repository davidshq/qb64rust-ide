# Spec Delta

## MODIFIED Requirements

### Requirement: The SUBs list

View, Outline, on Ctrl+Shift+O, SHALL open the Outline below the tree of the Files view, with every SUB and FUNCTION of
the programs that have an open file, their include files among them. They SHALL stand under the name of their file, in
the order they have in it. The main file of the program in front SHALL come first. The list SHALL follow the code as it
is typed.

#### Scenario: A program of two files
- **WHEN** `game.bas` holds `SUB greet` and includes `turn.bm`, which holds `FUNCTION total` and is not open, and the
  user presses Ctrl+Shift+O
- **THEN** the Outline lists `SUB greet` under `game.bas` and `FUNCTION total` under `turn.bm`

#### Scenario: A new SUB
- **WHEN** the list is open and the user types a new SUB
- **THEN** it appears in the list with no other command

#### Scenario: No SUBs
- **WHEN** the program has no SUB or FUNCTION
- **THEN** the Outline says so

## ADDED Requirements

### Requirement: The Outline is a part of the Files view

The Outline SHALL stand below the tree under a heading. A click on the heading SHALL close it to that heading, and open
it again. It SHALL be closed at the first start, and as the user left it at each later one. The line between the tree
and the Outline SHALL be movable.

#### Scenario: Opened by its heading
- **WHEN** the user clicks the heading OUTLINE
- **THEN** the SUBs and FUNCTIONs are listed below the tree, and the keys stay where they were

#### Scenario: The next start
- **WHEN** the Outline is open, and the user closes the IDE and starts it again
- **THEN** the Files view shows the tree and the Outline
