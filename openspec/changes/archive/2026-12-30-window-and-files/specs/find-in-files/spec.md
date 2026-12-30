# Spec Delta

## MODIFIED Requirements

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
