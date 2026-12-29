# files-panel Specification

## Purpose
The files of the program's folder beside the code, so that a program of many files can be moved around in without a
file dialog.

## Requirements

### Requirement: The Files panel shows a folder

View, Files, on Ctrl+Shift+E, SHALL open the Files tab of the left panel. It SHALL show the folder's name and, under it,
its folders and files as a tree: folders first, each kind by name in any case. A folder's contents SHALL be shown when
it is opened. Hidden files and folders, and names that start with a dot, SHALL not be shown. A folder that cannot be
read SHALL say so in its place.

#### Scenario: A program of several folders
- **WHEN** `cws.bas` is in front and the user presses Ctrl+Shift+E
- **THEN** the left panel shows the folder of `cws.bas`, with `commands` and `draw` before `cws.bas`, and `.git` is not
  listed

#### Scenario: A folder is opened
- **WHEN** the user clicks the folder `commands`
- **THEN** its files are shown under it, and a second click hides them

#### Scenario: A folder that cannot be read
- **WHEN** the user clicks a folder that Windows does not let them read
- **THEN** a line under it says that it could not be read, and why

### Requirement: The folder is the one of the program in front

With no folder opened by the user, the panel SHALL show the folder of the main file of the program that the file in
front belongs to, or the file's own folder when no program is known. While that main file, or the file without a known
program, is inside the folder shown, the folder SHALL stay the same. With a program never saved or the scratch program
in front, the folder shown before SHALL stay; with none before, the panel SHALL say that there is no folder yet, and
offer Open Folder.

#### Scenario: An include file in a subfolder
- **WHEN** `commands\army.bm` is in front, `cws.bas` in the folder above includes it, and the user opens the panel
- **THEN** the panel shows the folder of `cws.bas`

#### Scenario: The program is known later
- **WHEN** the panel shows `commands`, because no program of `commands\army.bm` was known yet, and the language server
  then says that `cws.bas` in the folder above includes it
- **THEN** the panel shows the folder of `cws.bas`

#### Scenario: Another file of the same folder
- **WHEN** the panel shows the folder of `cws.bas` and the user goes to `tests\rules_test.bas` in it
- **THEN** the panel still shows the folder of `cws.bas`

#### Scenario: A program elsewhere
- **WHEN** the user goes to the tab of a program in another folder
- **THEN** the panel shows that program's folder

#### Scenario: A new program
- **WHEN** the IDE was just started with an empty "Untitled" program and the user opens the panel
- **THEN** it says that there is no folder yet, with a button Open Folder

### Requirement: The user can open a folder

File, Open Folder SHALL ask for a folder and show it in the Files panel, which it opens. That folder SHALL stay, whatever
file is in front, until the user opens another one or chooses File, Close Folder. Neither command SHALL open or close a
file.

#### Scenario: A folder without a program in it
- **WHEN** the user chooses Open Folder and picks `games`
- **THEN** the Files panel shows `games`, and the file in front is the same as before

#### Scenario: The folder stays
- **WHEN** `games` is opened and the user goes to a program in another folder
- **THEN** the panel still shows `games`

#### Scenario: Close Folder
- **WHEN** the user then chooses Close Folder
- **THEN** the panel shows the folder of the program in front, and the same files are open

### Requirement: A file opens from the panel

A click on a file, or Enter on the chosen one, SHALL open it as File, Open does, and Go Back SHALL return to the place
left. The arrow keys SHALL move in the tree, and open and close folders. The panel SHALL stay open.

#### Scenario: A click
- **WHEN** the user clicks `army.bm`
- **THEN** `army.bm` is in front in a tab, and Alt+Left goes back to the file that was in front

#### Scenario: From the keyboard
- **WHEN** the user presses Ctrl+Shift+E, then Down until `army.bm` is chosen, then Enter
- **THEN** `army.bm` is in front, and the next key types into it

### Requirement: The panel marks the file in front

While the panel is open it SHALL mark the file in front when that file is in the folder shown, opening the folders it
is in and bringing it into view.

#### Scenario: Going to another tab
- **WHEN** the panel is open, `commands` is closed in it, and the user goes to the tab of `commands\army.bm`
- **THEN** `commands` is open in the panel and `army.bm` is marked

### Requirement: The panel follows the disk

The panel SHALL show files made, renamed and deleted since, at the latest when the user comes back to the window, after a
save, and after a build. Folders that were open SHALL stay open.

#### Scenario: A file made in the Explorer
- **WHEN** the user makes `new.bm` in the shown folder with another program and comes back to the IDE
- **THEN** the panel lists `new.bm`, and the folders that were open are still open

#### Scenario: Save As
- **WHEN** the user saves a new program as `turn.bm` into the shown folder
- **THEN** the panel lists `turn.bm`

### Requirement: A right-click offers what can be done with a row

The menu of a file SHALL hold Open and Show in Explorer. The menu of a folder SHALL hold Find in This Folder and Show in
Explorer. The panel SHALL not make, rename, move or delete a file.

#### Scenario: Show in Explorer
- **WHEN** the user right-clicks `title.png` and chooses Show in Explorer
- **THEN** the Explorer opens its folder with `title.png` selected

#### Scenario: Find in This Folder
- **WHEN** the user right-clicks `commands` and chooses Find in This Folder
- **THEN** the Find Results tab is open with the keys in its box, and says that it searches in `commands`
