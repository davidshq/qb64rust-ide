# Spec Delta

## MODIFIED Requirements

### Requirement: Each open file has a tab

Each open file SHALL have a tab with its own text, cursor, scroll position and undo. The row of tabs SHALL be shown
for one file too. A tab SHALL show the file's name, and a mark while
the file has unsaved changes. Two open files of the same name SHALL also show their folders.

#### Scenario: A second file
- **WHEN** `game.bas` is open and the user opens `menu.bas`
- **THEN** a row of two tabs is shown, with `menu.bas` in front

#### Scenario: Undo belongs to the file
- **WHEN** the user types `X` in `game.bas`, goes to `menu.bas` and back, and presses Ctrl+Z
- **THEN** the `X` in `game.bas` is gone, and `menu.bas` is unchanged

#### Scenario: One file
- **WHEN** one file is open
- **THEN** the row of tabs holds its tab

#### Scenario: Two files of one name
- **WHEN** `a\main.bas` and `b\main.bas` are open
- **THEN** their tabs name the folders `a` and `b`

## ADDED Requirements

### Requirement: One tab is reused while files are looked at

A click on a file in the tree SHALL show it in one tab that the next such click reuses, with its name in italics. The
tab SHALL stay, and its name be upright, once the file is edited or saved, or its tab or its row is double-clicked. A
click on a file that has a tab already SHALL bring that one to the front.

#### Scenario: Looking through three files
- **WHEN** `cws.bas` is open and the user clicks `army.bm`, `battle.bm` and `city.bm` in the tree, one after the other
- **THEN** there are two tabs, `cws.bas` and `city.bm`, the second in italics

#### Scenario: An edit
- **WHEN** `army.bm` is in the reused tab, and the user types in it and then clicks `battle.bm`
- **THEN** there are tabs for both files, and only `battle.bm` is in italics

#### Scenario: A double-click on the tab
- **WHEN** the user double-clicks the tab of `army.bm`, which is in italics
- **THEN** its name is upright, and the next click in the tree opens another tab

### Requirement: Only the tree reuses a tab

A file opened in any other way, such as File, Open, the box Find a File, a search result or going to a definition, SHALL
open in a tab that stays. A file that gave up the reused tab SHALL not be among the closed tabs to be reopened, and Go
Back SHALL still return to it.

#### Scenario: Going back
- **WHEN** the user clicks `army.bm` and then `battle.bm` in the tree, and presses Alt+Left
- **THEN** `army.bm` is in front at the place left

#### Scenario: A definition
- **WHEN** `army.bm` is in the reused tab and the user goes to a definition in `city.bm`
- **THEN** `city.bm` opens in a tab that stays, and `army.bm` is still in the reused tab
