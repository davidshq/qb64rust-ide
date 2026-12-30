# files-panel Specification

## Purpose
The files of the program's folder beside the code, so that a program of many files can be moved around in without a
file dialog.

## Requirements

### Requirement: The Files panel shows a folder

View, Files, on Ctrl+Shift+E, SHALL open the Files view in the left panel. It SHALL show the folder's name and, under
it, its folders and files as a tree: folders first, each kind by name in any case. A folder's contents SHALL be shown
when it is opened. Hidden files and folders, and names that start with a dot, SHALL not be shown. A folder that cannot
be read SHALL say so in its place.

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

A click on a file SHALL show it in the reused tab and leave the keys in the tree. A double-click, or Enter on the chosen
one, SHALL open it in a tab that stays, with the keys in the code. Go Back SHALL return to the place left. The arrow
keys SHALL move in the tree, and open and close folders. The panel SHALL stay open.

#### Scenario: A click
- **WHEN** the user clicks `army.bm`
- **THEN** `army.bm` is in front in the reused tab, the arrow keys still move in the tree, and Alt+Left goes back to the
  file that was in front

#### Scenario: From the keyboard
- **WHEN** the user presses Ctrl+Shift+E, then Down until `army.bm` is chosen, then Enter
- **THEN** `army.bm` is in front, and the next key types into it

#### Scenario: A double-click
- **WHEN** the user double-clicks `army.bm`
- **THEN** `army.bm` is in front in a tab that stays, and the next key types into it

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

The menu of a row SHALL hold New File, New Folder, Reveal in File Explorer, Cut, Copy, Paste, Copy Path, Rename and
Delete, each with its key if it has one. That of a folder SHALL also hold Find in This Folder. Paste SHALL be off while
nothing was cut or copied. A right-click beside the rows SHALL offer what can be done with the folder at the top. Copy
Path SHALL put the whole path on the clipboard as text.

#### Scenario: Show in Explorer
- **WHEN** the user right-clicks `title.png` and chooses Reveal in File Explorer
- **THEN** the Explorer opens its folder with `title.png` selected

#### Scenario: Find in This Folder
- **WHEN** the user right-clicks `commands` and chooses Find in This Folder
- **THEN** the Search view is open with the keys in its box, and says that it searches in `commands`

### Requirement: A box finds a file by its name

Above the tree SHALL stand a box "Find a file". Search, Find a File, on Ctrl+P, SHALL open the Files view with the keys
in it. While something is typed, the files whose path in the folder holds each typed word, in any letter case, SHALL
take the place of the tree, those with the words in their name first. The arrow keys SHALL choose one, and Enter SHALL
open it in a tab that stays. Esc or an empty box SHALL bring the tree back.

#### Scenario: Part of a name
- **WHEN** the user presses Ctrl+P, types `rail` and presses Enter
- **THEN** `rules\railroad.bm` is in front, the next key types into it, and the box is empty

#### Scenario: A folder and a name
- **WHEN** the user types `tests rules`
- **THEN** `tests\rules_test.bas` is listed

#### Scenario: Nothing found
- **WHEN** no file holds what is typed
- **THEN** the panel says so in place of the tree

#### Scenario: Esc
- **WHEN** the user presses Ctrl+P, types `rail` and presses Esc
- **THEN** the tree is shown with the same folders open, and the keys are in the code

### Requirement: The box leaves out what Find in Files leaves out

The box SHALL list files of every kind, and SHALL leave out hidden files and folders and what a `.gitignore` names. It
SHALL show at most 100 files, and SHALL say when there are more. It SHALL look through at most 20,000 files of the
folder, and SHALL say when the folder has more.

#### Scenario: Copies made by a test run
- **WHEN** `.gitignore` names `tests/out/`, which holds copies of `cws.bas`, and the user types `cws.bas`
- **THEN** only the program's own `cws.bas` is listed

### Requirement: Errors are marked in the tree

A file with errors that the language server reports for an open program SHALL have its name in red and their number at
the right of its row, also when the file itself is not open. Each folder around it SHALL have a red name and a dot. The
marks SHALL follow the code as it is typed.

#### Scenario: An error in an include file
- **WHEN** line 74 of `rules\railroad.bm` lacks a `)` and `cws.bas`, which includes it, is open
- **THEN** `railroad.bm` is red with the number 1, and the folder `rules` is red with a dot

#### Scenario: The error is gone
- **WHEN** the user adds the `)`
- **THEN** both are as before

### Requirement: Git's changes are marked in the tree

In a Git repository a file changed since the last commit SHALL show M, one that Git does not know U, one newly added A,
and one with a merge conflict an exclamation mark, each with the name in a color of its own. A folder around it SHALL
have that color and a dot, and errors SHALL win over it. What `.gitignore` names SHALL be gray. Without Git, or outside
a repository, none of these SHALL be shown and nothing SHALL be said.

#### Scenario: Changed and new
- **WHEN** `docs\review.md` was changed since the last commit and `notes.txt` was never added
- **THEN** `review.md` shows M, `docs` has a dot, and `notes.txt` shows U

#### Scenario: Errors and a change
- **WHEN** `railroad.bm` has one error and was changed since the last commit
- **THEN** its row shows `1, M` in red

#### Scenario: Git is not installed
- **WHEN** the folder holds a `.git` and the system has no Git
- **THEN** the tree shows its files without these marks, and no error is shown

### Requirement: Git's marks follow the disk

Git's marks and the branch SHALL be brought up to date whenever the tree is, and after a change made in the tree. The
window SHALL stay usable meanwhile. The IDE SHALL change nothing in the repository to learn them.

#### Scenario: A commit made elsewhere
- **WHEN** the user commits all changes in a terminal and comes back to the IDE
- **THEN** no row shows M any more

#### Scenario: A save
- **WHEN** the user changes `cws.bas`, which was as committed, and saves it
- **THEN** its row shows M

### Requirement: The program that Run starts is marked

The file that F5 would build SHALL have a ▷ at the right of its row, with no words, after its other marks. Under the
mouse it SHALL say that Run starts this program. When F5 would build no file of the folder shown, no row SHALL have it.

#### Scenario: An include file in front
- **WHEN** `rules\army.bm` is in front and `cws.bas` includes it
- **THEN** the row of `cws.bas` has the ▷

#### Scenario: Changed since the last commit
- **WHEN** `cws.bas` is the program that Run starts and was changed since the last commit
- **THEN** its row shows `M ▷`

#### Scenario: Another program
- **WHEN** the user goes to the tab of `tests\rules_test.bas`, a program of its own
- **THEN** the ▷ is at `rules_test.bas`, and no longer at `cws.bas`

### Requirement: All folders can be closed at once

A button beside the folder's name SHALL close every folder of the tree.

#### Scenario: Collapse All
- **WHEN** `rules` and `rules\army` are open and the user clicks Collapse All
- **THEN** only the rows at the top are shown
