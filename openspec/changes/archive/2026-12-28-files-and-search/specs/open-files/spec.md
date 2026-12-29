# Spec Delta

## ADDED Requirements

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
