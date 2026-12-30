# find-in-files Specification

## Purpose
Finding a text in all files of the program's folder, and replacing it there, without losing sight of what is changed.

## Requirements

### Requirement: Find in Files searches the folder

Search, Find in Files, on Ctrl+Shift+F, SHALL open the Search view in the left panel with the keys in its search box.
The box SHALL hold the selected text when that is within one line, else the text last searched for, selected. Enter
SHALL search the folder that the Files panel shows or would show, with its subfolders, and every open file. With no
folder, it SHALL search the open files. The view SHALL name what it searches.

#### Scenario: A word of the program
- **WHEN** `Supply` is selected in `army.bm` and the user presses Ctrl+Shift+F and Enter
- **THEN** the Search view lists the lines with `Supply` in all files of the program's folder, comments and strings
  among them

#### Scenario: The Files panel is closed
- **WHEN** no panel is open and the user searches
- **THEN** the folder of the program in front is searched, and the left panel shows the Search view

#### Scenario: A program never saved
- **WHEN** only an "Untitled" program is open and the user searches for a word in it
- **THEN** its lines are listed

#### Scenario: The empty program of the start
- **WHEN** a folder is open, the "Untitled" program that the IDE started with is unchanged, and the user searches
- **THEN** that program is not searched

#### Scenario: Nothing is found
- **WHEN** no file holds the text
- **THEN** the view says that nothing was found, and in how many files it looked

### Requirement: One folder can be searched alone

After Find in This Folder in the Files panel, a search SHALL look only in that folder and its subfolders, and in the open
files that are inside it. The next Ctrl+Shift+F SHALL search the whole folder again.

#### Scenario: A subfolder
- **WHEN** the user chooses Find in This Folder on `commands` and searches for a word that `cws.bas` above it holds too
- **THEN** only lines of files in `commands` are listed, also while `cws.bas` is open

### Requirement: Letter case and whole words are the choices

A search SHALL find the text exactly as typed, with letters in any case. With Match Case on, the case SHALL count. With
Whole Word on, a match with a letter, a digit or `_` right before or after it SHALL not count. Both SHALL be off at the
start and keep their state while the window is open. A search SHALL not reach over the end of a line.

#### Scenario: Any case
- **WHEN** the user searches for `supply`
- **THEN** lines with `Supply` and `SUPPLY` are listed

#### Scenario: Whole Word
- **WHEN** Whole Word is on and the user searches for `army`
- **THEN** a line with `army.strength` is listed, and one with only `MoveArmy` is not

### Requirement: An open file is searched as it stands in the window

For an open file the search SHALL use the text in its tab, with its unsaved changes. Any other file SHALL be read in the
encoding it would open in when nothing declares one.

#### Scenario: Unsaved text
- **WHEN** the user types `CALL Retreat` in `army.bm` without saving and searches for `Retreat`
- **THEN** that line is listed

#### Scenario: Code page 437
- **WHEN** a closed file holds the bytes `C9 CD BB` and the user searches for `╔═╗`
- **THEN** its line is listed

### Requirement: What is not the user's own text is left out

The search SHALL leave out hidden files and folders, names that start with a dot, files that are not text, and what a
`.gitignore` in the Files panel's folder or below it names, also when only a subfolder is searched. It SHALL not follow
links to other folders. A file over 4 MB SHALL be left out, and the view SHALL say how many were, and how many files
could not be read.

#### Scenario: Copies made by a build
- **WHEN** `.gitignore` names `build/` and `build` holds a copy of a file with the text
- **THEN** only the file itself is listed

#### Scenario: A subfolder of the program
- **WHEN** the `.gitignore` beside `cws.bas` names `tests/out/`, and the user chooses Find in This Folder on `tests`
- **THEN** no file in `tests\out` is listed

#### Scenario: An ignored file that is open
- **WHEN** a file named in `.gitignore` is open and holds the text
- **THEN** its lines are listed

#### Scenario: A folder without Git
- **WHEN** the folder has a `.gitignore` and is not a Git repository
- **THEN** the `.gitignore` counts all the same

#### Scenario: A very large file
- **WHEN** the folder holds a text file of 10 MB
- **THEN** the view says that one file over 4 MB was not searched

### Requirement: The results are lines that can be gone to

Each line with a match SHALL be one row with its file, its line number and its text around the first match, with the
matches marked. A file in a subfolder SHALL be shown with its path from the searched folder. The rows SHALL be in the
order of the files' paths, then of the lines. The view SHALL say how many matches are in how many files. A click SHALL
go to the first match of the line, and Go Back SHALL return.

#### Scenario: Going to a result
- **WHEN** the user clicks the row of `commands\army.bm`, line 88
- **THEN** `army.bm` is in front with the cursor at the match in line 88, that line is in view, and the results are
  still listed

#### Scenario: A program closed without saving
- **WHEN** a result is in a program never saved, whose tab was closed since, and the user clicks its row
- **THEN** no file is opened, and the status line says that the program is not open any more

#### Scenario: All uses after a search
- **WHEN** results are listed and the user presses Shift+F12 on a name
- **THEN** the view lists the uses of that name in their place, and offers no Replace

### Requirement: A long search can be stopped

The window SHALL stay usable during a search. A search that takes more than a second SHALL say in the view how many
files it has looked in, with a button Stop. A new search SHALL end the one before it. A search SHALL end at 2,000 lines.
After a stop or at that limit the lines found SHALL be shown, and the view SHALL say that there may be more.

#### Scenario: Stop
- **WHEN** a search of a very large folder runs and the user clicks Stop
- **THEN** the lines found so far are listed, and the view says that the search was stopped

#### Scenario: Too many lines
- **WHEN** the user searches for `e` in a large program
- **THEN** 2,000 lines are listed, and the view says that there may be more

### Requirement: The results can be replaced

Under the search box SHALL be a box for a new text and a button that says how many matches in how many files it replaces.
It SHALL replace every match listed with the new text as typed, in open and closed files alike. Files that were not
open SHALL be opened, no file SHALL be saved, and one Undo in a file SHALL take back its changes. The list SHALL then be
empty, and the status line SHALL say how many matches in how many files were replaced and that they are not saved yet.

#### Scenario: Three files
- **WHEN** seven matches of `Suply` in three files are listed, the user types `Supply` in the second box and clicks the
  button "Replace 7 in 3 files"
- **THEN** the three files are open with the changes, marked unsaved, and Ctrl+Z in one of them takes back that file's
  changes

#### Scenario: Some matches are the new text already
- **WHEN** `supply` and `Supply` in two closed files are listed, and the user replaces them with `Supply`
- **THEN** only the file with `supply` is opened and changed, and the status line counts one match

#### Scenario: Nothing typed in the second box
- **WHEN** the second box is empty and the user clicks the button
- **THEN** the matches are deleted, and Undo brings them back

### Requirement: Replace changes all of the results or nothing

Replace SHALL change nothing, and the view SHALL say why, when a file's matches are no longer those listed, or a file
cannot be read. It SHALL then open no file either. The button SHALL be off, with the reason beside it, when the list is
not complete, when the search box or a choice was changed since the search, or when the matches are in more than 50
files.

#### Scenario: A file was changed meanwhile
- **WHEN** results are listed, the user deletes one of the lines in its tab, and clicks Replace
- **THEN** no file is changed, and the view says that the file was changed and to search again

#### Scenario: A file was deleted meanwhile
- **WHEN** a closed file of the results is deleted on disk, and the user clicks Replace
- **THEN** no file is changed or opened, and the view names the file that was not found

#### Scenario: The list was cut off
- **WHEN** a search ended at 2,000 lines
- **THEN** Replace is off, and the view says that the search is not complete
