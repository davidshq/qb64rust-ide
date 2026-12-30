# open-files Specification

## Purpose
Several files open at once in one window, each with its own text, cursor and undo, and the ways to move between
them without losing anything.

## Requirements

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

### Requirement: A file is open once

Opening a file that is already open SHALL bring its tab to the front and SHALL not read it into a second one.

#### Scenario: Opened again
- **WHEN** `game.bas` is open with unsaved changes and the user opens `game.bas` again
- **THEN** its tab comes to the front with the changes still there

### Requirement: The keys of the tabs

Ctrl+Tab SHALL go to the next tab and Ctrl+Shift+Tab to the one before, around the ends. Ctrl+W SHALL close the tab
in front, as the ✕ on a tab closes that tab.

#### Scenario: Around the end
- **WHEN** the last of three tabs is in front and the user presses Ctrl+Tab
- **THEN** the first tab is in front

### Requirement: Closing a tab with unsaved changes asks

Closing a tab whose file has unsaved changes SHALL ask, naming the file, with the choices Save, Don't Save and
Cancel. The tab SHALL close after Save only when the file was written. A tab with no unsaved changes, and a program
never saved that is empty or as the IDE started it, SHALL close with no question. Closing the last tab SHALL leave a
new, empty program.

#### Scenario: Save
- **WHEN** the user changes `game.bas`, presses Ctrl+W and chooses Save
- **THEN** `game.bas` is written and the tab closes

#### Scenario: Don't Save
- **WHEN** the user changes `game.bas`, presses Ctrl+W and chooses Don't Save
- **THEN** the tab closes, and `game.bas` on disk is unchanged

#### Scenario: Cancel
- **WHEN** the user changes `game.bas`, presses Ctrl+W and chooses Cancel or presses Esc
- **THEN** the tab stays open with its changes

#### Scenario: Save that writes nothing
- **WHEN** the user closes a changed "Untitled" program, chooses Save and cancels the question where to save it
- **THEN** the tab stays open with its text

#### Scenario: The last tab
- **WHEN** one file with no unsaved changes is open and the user presses Ctrl+W
- **THEN** the editor holds an empty program called "Untitled"

### Requirement: A closed tab can be reopened

Reopen Closed Tab in the File menu, on Ctrl+Shift+T, SHALL open the file of the last closed tab again at its cursor,
then the one closed before it, up to ten. It SHALL show the file as it is on disk. This SHALL work after the IDE was
closed and started again. A program never saved SHALL not be among them.

#### Scenario: Reopened
- **WHEN** the user closed `game.bas` with the cursor on line 40 and presses Ctrl+Shift+T
- **THEN** `game.bas` is open with the cursor on line 40

### Requirement: Go to line

Go to Line in the Search menu, on Ctrl+G, SHALL ask for a line number above the code and put the cursor at the start
of that line. A number past the end SHALL go to the last line. Esc SHALL close the question and leave the cursor
where it was.

#### Scenario: A line in the program
- **WHEN** the user presses Ctrl+G, types `120` and presses Enter
- **THEN** the cursor is at the start of line 120, and that line is in view

#### Scenario: Past the end
- **WHEN** the program has 50 lines and the user goes to line 120
- **THEN** the cursor is on line 50

#### Scenario: Not a number
- **WHEN** the user types `abc` and presses Enter
- **THEN** the cursor stays, and the question says that it needs a line number

### Requirement: Go back and go forward

Go Back (Alt+Left) and Go Forward (Alt+Right) in the Search menu SHALL move through the places the user jumped from
and to, in any open file. A jump is going to a definition, a problem, a line or another tab. Going back to a file
that was closed SHALL open it again.

#### Scenario: Back from a definition
- **WHEN** the user goes from line 80 of `game.bas` to a definition in `turn.bm` and presses Alt+Left
- **THEN** `game.bas` is in front with the cursor on line 80, and Alt+Right goes to `turn.bm` again

#### Scenario: Nothing to go back to
- **WHEN** the user has made no jump and presses Alt+Left
- **THEN** nothing changes

### Requirement: A file changed by another program is loaded again

When the window becomes active and an open file with no unsaved changes was changed on disk, the IDE SHALL show the
file's new text, keep the cursor on its line, and say so in the status line. Undo SHALL bring the old text back.

#### Scenario: Changed elsewhere, unchanged here
- **WHEN** another program changes `game.bas` and the user returns to the IDE, where it has no unsaved changes
- **THEN** the editor shows the new text

### Requirement: A file changed in both places is never overwritten unasked

When a file with unsaved changes was also changed on disk, the IDE SHALL say so above the code and offer to keep the
text in the editor, to load the file on disk, or to compare them. Until the user chooses, Save and Run SHALL not
write the file. The text not chosen SHALL be in the file's local history, unless the history is turned off.

#### Scenario: Save does not overwrite
- **WHEN** `game.bas` has unsaved changes, another program changes it, and the user presses Ctrl+S
- **THEN** the file on disk is not written, and the three choices are shown

#### Scenario: Keep the text in the editor
- **WHEN** the user then chooses to keep the text in the editor
- **THEN** the next Ctrl+S writes it, and the other program's version is in the history of `game.bas`

#### Scenario: Load the file on disk
- **WHEN** the user instead chooses to load the file on disk
- **THEN** the editor shows it, and the unsaved text is in the history of `game.bas`

#### Scenario: Save As
- **WHEN** the user instead saves the text as `copy.bas`
- **THEN** the choices are gone, `copy.bas` is saved as any other file, and `game.bas` is not written

#### Scenario: A change that cannot be read
- **WHEN** another program changed `game.bas` and still keeps it from being read when the user presses Ctrl+S
- **THEN** the file on disk is not written, and the status line says that it was not saved

### Requirement: A file deleted on disk stays open

When an open file no longer exists on disk, its tab SHALL stay with its text and be marked unsaved, and Save SHALL
write the file again.

#### Scenario: Deleted elsewhere
- **WHEN** another program deletes `game.bas` while it is open
- **THEN** its tab is marked unsaved, and Ctrl+S writes `game.bas` again

### Requirement: A file that is not BASIC opens as plain text

A file SHALL be BASIC when its name ends in `.bas`, `.bi`, `.bm` or `.inc`, in any case, and so SHALL a program never
saved. Any other file SHALL open as plain text: without BASIC's colors, errors, completion or typing aids. Editing, Find,
saving, the history and Undo SHALL work as for BASIC. Save As to a name of the other kind SHALL change the file's kind,
with the cursor at its place; Undo SHALL not reach back past that save. A program saved as plain text SHALL lose its
breakpoints.

#### Scenario: The settings file
- **WHEN** the user opens `qb64rust.toml`
- **THEN** it is shown in one color with no error under it, and the status line reports no BASIC error

#### Scenario: Saved as a program
- **WHEN** the user saves the open `notes.txt` as `notes.bas`
- **THEN** it has BASIC's colors, its errors are shown, and the cursor is where it was

### Requirement: Commands for BASIC leave plain text alone

With a plain text file in front, the commands that know BASIC SHALL change nothing, and the status line SHALL say that
the file is not BASIC. They are Comment or Uncomment, Rename, Quick Fix, Format This File, Parameter Hint, Find All Uses,
Breakpoint on This Line, Run to the Cursor, Watch This Name and going to a definition. Converting the encoding SHALL
change only the encoding, and SHALL add no line to the file.

#### Scenario: Comment
- **WHEN** `qb64rust.toml` is in front and the user presses Ctrl+/
- **THEN** its text is unchanged, and the status line says that `qb64rust.toml` is not BASIC

#### Scenario: Find All Uses
- **WHEN** `qb64rust.toml` is in front and the user presses Shift+F12
- **THEN** the status line says that `qb64rust.toml` is not BASIC, and does not say that the language server is missing

#### Scenario: Convert
- **WHEN** `notes.txt` is in front and the user chooses Convert to Code Page 437
- **THEN** the next save writes it in code page 437, and no line `'$ENCODING:CP437` was added

### Requirement: Plain text is not run

With a plain text file in front, Run, Build Only and Check Without Building SHALL build nothing, and the status line SHALL
say that the file is not a program.

#### Scenario: Run
- **WHEN** `README.md` is in front and the user presses F5
- **THEN** nothing is built, and the status line says that `README.md` is not a program

### Requirement: A file that is not text does not open

A file with a zero byte in its first 8,000 bytes SHALL not open, whether chosen in the Files panel, in File, Open or in
another way. The status line SHALL say that it is not a text file.

#### Scenario: A picture
- **WHEN** the user clicks `title.png` in the Files panel
- **THEN** no tab is opened, and the status line says that `title.png` is not a text file

### Requirement: A very large file does not open

A file over 50 MB SHALL not open, and SHALL not be read. The status line SHALL give its size and the limit.

#### Scenario: A large log
- **WHEN** the user clicks `trace.log` of 500 MB in the Files panel
- **THEN** no tab is opened, and the status line says that `trace.log` has 500 MB and that the IDE opens files up to 50 MB

### Requirement: An open file that would no longer open keeps its text

When another program changes an open file so that it is no longer text or is over 50 MB, the tab SHALL keep its text and
be marked unsaved, and the status line SHALL say why. Save SHALL not write over that file. The same SHALL hold for
unsaved text that comes back at the next start.

#### Scenario: A picture in the place of the text
- **WHEN** another program writes a picture to the open `data.txt` and the user returns to the IDE
- **THEN** the tab still shows the text and is marked unsaved, and the status line says that `data.txt` is not a text
  file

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
