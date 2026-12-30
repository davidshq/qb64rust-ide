# file-changes Specification

## Purpose
Making, renaming, moving, copying and deleting the files of a program in the Files view, without breaking the open tabs
or the program that includes them.

## Requirements

### Requirement: A new file or folder is made in the tree

New File and New Folder, in the menu of a row and as buttons beside the folder's name, SHALL open a box for the name in
the tree: in the chosen folder, in the folder of the chosen file, or at the top when nothing is chosen. Enter SHALL make
it, and Esc or an empty name SHALL make nothing. A file named without an extension SHALL get `.bas`. A new file SHALL
open in a tab with the keys in it.

#### Scenario: A new include file
- **WHEN** the user right-clicks `rules`, chooses New File, types `supply.bm` and presses Enter
- **THEN** `rules\supply.bm` is there, empty, is in front in a tab, and the next key types into it

#### Scenario: A name without an extension
- **WHEN** the user makes a file and types `turn`
- **THEN** the file is `turn.bas`

#### Scenario: A new folder
- **WHEN** the user chooses New Folder with `cws.bas` chosen, and types `music`
- **THEN** the folder `music` is beside `cws.bas`, and is chosen in the tree

#### Scenario: Esc
- **WHEN** the user chooses New File, types a name and presses Esc
- **THEN** no file is made, and the tree is as before

### Requirement: A name that cannot be used is refused at the box

When a name exists already in that folder in any letter case, is not one that the system allows, or holds a `\` or `/`,
the box SHALL stay open with what was typed and SHALL say what is wrong. No file SHALL be changed. When the system
refuses the change itself, the box SHALL give its reason.

#### Scenario: The name is taken
- **WHEN** the user renames `army.bm` to `Battle.bm`, and `battle.bm` is beside it
- **THEN** the box stays open and says that `battle.bm` exists already, and both files are as before

#### Scenario: Only the letter case
- **WHEN** the user renames `ARMY.BM` to `army.bm`
- **THEN** the file is called `army.bm`

### Requirement: A file or a folder is renamed in the tree

Rename in the menu of a row, and F2 with the keys in the tree, SHALL put a box in the row with the name in it, the part
before the extension selected. Enter SHALL rename it on disk at once. F2 in the code SHALL still rename the name under
the cursor.

#### Scenario: F2 on a file
- **WHEN** `army.bm` is chosen in the tree, the keys are there, and the user presses F2, types `army_rules` and presses
  Enter
- **THEN** the file is `army_rules.bm`

#### Scenario: A file that came there meanwhile
- **WHEN** another program makes `navy.bm` after the user typed that name for `army.bm`, and before the file is renamed
- **THEN** both files are as before, and the box says that `navy.bm` exists already

#### Scenario: A name that another tab has
- **WHEN** `army.bm` was deleted while its tab had unsaved changes, and the user renames `battle.bm` to `army.bm`
- **THEN** `battle.bm` keeps its name, and the box says that `army.bm` is open in another tab

#### Scenario: F2 in the code
- **WHEN** the cursor is in the code on `greet` and the user presses F2
- **THEN** the box for the new name of `greet` opens, and no file is renamed

### Requirement: Files are cut, copied and pasted

Cut, Copy and Paste in the menu of a row, on Ctrl+X, Ctrl+C and Ctrl+V with the keys in the tree, SHALL move or copy the
chosen file or folder into the folder pasted into. A copy whose name is taken there SHALL get the word "copy" at the end
of its name, and a number after the first one. A cut file whose name is taken there SHALL stay where it was, and the
status line SHALL say why.

#### Scenario: A copy beside the file
- **WHEN** the user copies `turn.bm` and pastes twice in the same folder
- **THEN** `turn copy.bm` and `turn copy 2.bm` are beside it

#### Scenario: Cut and paste
- **WHEN** the user cuts `supply.bm` and pastes on the folder `rules`
- **THEN** the file is in `rules`, and not where it was

#### Scenario: A folder into itself
- **WHEN** the user cuts `rules` and pastes on `rules\army`
- **THEN** nothing is moved, and the status line says that a folder cannot be moved into itself

### Requirement: Dragging moves, after a question

Dragging a file or a folder onto a folder of the tree, or onto the folder's name at the top, SHALL ask whether to move
it, naming both, and SHALL move it only on a yes.

#### Scenario: Moved
- **WHEN** the user drags `supply.bm` onto `rules` and answers Move
- **THEN** the file is in `rules`

#### Scenario: Dropped by mistake
- **WHEN** the user drags `supply.bm` onto `rules` and answers Cancel or presses Esc
- **THEN** the file is where it was

### Requirement: Delete goes to the Recycle Bin, after a question

Delete in the menu of a row, and the key Delete with the keys in the tree, SHALL ask, naming the file or the folder, and
SHALL then move it to the Recycle Bin. Where the system has none for that place, the question SHALL say that it is
deleted for good before anything is deleted. When the deletion fails, the status line SHALL say why.

#### Scenario: Deleted
- **WHEN** `old.bm` is chosen in the tree, and the user presses Delete and answers Move to the Recycle Bin
- **THEN** the tree no longer lists `old.bm`, and it is in the Recycle Bin

#### Scenario: Cancel
- **WHEN** the user presses Delete and answers Cancel
- **THEN** the file is still there

#### Scenario: Delete in the code
- **WHEN** the cursor is in the code and the user presses Delete
- **THEN** the character after the cursor is deleted, and no question is asked

### Requirement: Open tabs follow their files

The tab of a renamed or moved file, or of one in a renamed or moved folder, SHALL stay open under the new name, with its
text, unsaved changes, cursor and scroll position. Its breakpoints and the versions of its history SHALL go along, and
Save SHALL write to the new place. A program that ran with settings of its own, such as its command line, SHALL keep
them.

#### Scenario: Unsaved changes
- **WHEN** `army.bm` is open with unsaved changes and a breakpoint on line 5, and the user renames it to `army_rules.bm`
- **THEN** the tab is called `army_rules.bm`, still has the unsaved changes and the breakpoint, and Ctrl+S writes
  `army_rules.bm`

#### Scenario: The history
- **WHEN** a file with five saved versions is renamed and the user opens its history
- **THEN** the five versions are listed

#### Scenario: A folder
- **WHEN** `rules\army.bm` is open and the user renames the folder `rules` to `law`
- **THEN** the tab is that of `law\army.bm`

### Requirement: The tab of a deleted file closes unless it has changes

After a deletion in the tree, the tab of a deleted file with no unsaved changes SHALL close. One with unsaved changes
SHALL stay open, marked unsaved, as for a file deleted by another program.

#### Scenario: Unsaved changes
- **WHEN** `old.bm` is open with unsaved changes and the user deletes it in the tree
- **THEN** its tab is still open with the text, and Ctrl+S writes the file again

### Requirement: The lines that include a renamed file are offered for change

After a rename or a move, when `$INCLUDE` lines name a file by its old place, the IDE SHALL ask whether to change them,
listing each with its file and line number. The choices SHALL be Change, with the number of lines, Leave Them, and
Always Change Them. Esc SHALL leave them. The lines SHALL be looked for in the folder of the Files view, in open files
with their unsaved text. A moved file's own `$INCLUDE` lines SHALL count too.

#### Scenario: Two programs include the file
- **WHEN** `cws.bas`, line 208, and `tests\rules_test.bas`, line 466, include `rules/army.bm`, and the user renames that
  file to `army_rules.bm`
- **THEN** the IDE asks, listing both lines, with the button "Change 2 Lines"

#### Scenario: Changed
- **WHEN** the user then clicks "Change 2 Lines"
- **THEN** line 208 of `cws.bas` is `'$INCLUDE: 'rules/army_rules.bm'`, and both programs build

#### Scenario: Left
- **WHEN** the user clicks Leave Them
- **THEN** no line is changed, and the file has its new name

#### Scenario: The moved file includes another
- **WHEN** `rules\army.bm` holds `'$INCLUDE: 'leaders.bm'` and is moved to the folder above
- **THEN** its line becomes `'$INCLUDE: 'rules/leaders.bm'` when the user chooses Change

#### Scenario: No line names it
- **WHEN** the user renames `notes.txt`, which no program includes
- **THEN** nothing is asked

### Requirement: Always Change Them can be taken back

After Always Change Them the lines SHALL be changed from then on with no question, and the status line SHALL say how
many lines in how many files were changed. Settings SHALL hold this choice, where it can be turned back to asking.

#### Scenario: The next rename
- **WHEN** the user chose Always Change Them, and renames a file that one line includes
- **THEN** nothing is asked, the line is changed, and the status line says "1 line in 1 file changed"

### Requirement: Changed include lines are on disk

The changed lines SHALL be written to disk at once. In an open file each file's changes SHALL be one step of Undo. A
file that had other unsaved changes SHALL not be saved, and SHALL be marked unsaved as before. When a file cannot be
changed, no line in any file SHALL be changed, and the status line SHALL name that file.

#### Scenario: A file that is not open
- **WHEN** the lines are changed and `tests\rules_test.bas` is not open
- **THEN** it holds the new line on disk, in its own encoding, and no tab is opened for it

#### Scenario: A file with unsaved changes
- **WHEN** `cws.bas` is open with unsaved changes and its line is changed
- **THEN** the tab holds both, and is still marked unsaved

#### Scenario: A file that cannot be written
- **WHEN** `tests\rules_test.bas` is read-only and the user clicks "Change 2 Lines"
- **THEN** `cws.bas` is unchanged too, and the status line names `tests\rules_test.bas`

### Requirement: What the IDE cannot mend is said

When the lines could not be looked for, because the language server is missing or does not know how, or because the
folder has too many files, the status line SHALL say after the rename that lines which name the file were not looked
for, or not all. When a renamed file is a module that `IMPORT` finds by its name, or the main file that `qb64rust.toml`
names, the status line SHALL say what still names it.

#### Scenario: A module
- **WHEN** the user renames `words.bas`, which holds `MODULE Words`
- **THEN** the status line says that `IMPORT` finds a module by the name of its file

#### Scenario: An older toolchain
- **WHEN** the language server cannot look for the lines, and the user renames `army.bm`
- **THEN** the file is renamed, and the status line says that lines which include it were not looked for
