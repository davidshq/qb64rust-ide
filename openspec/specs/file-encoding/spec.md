# file-encoding Specification

## Purpose
Reading and writing a file in its own encoding and form, so that an old BASIC file is shown as its author saw it and
is not damaged by a save.

## Requirements

### Requirement: A file opens in its own encoding

A file SHALL be read in the encoding QB64Rust finds declared for it, in the file or in `qb64rust.toml`. With none
declared, a file that holds bytes above 127 SHALL be read as UTF-8 when it is valid UTF-8, and any other file as code
page 437. A file declared UTF-8 that is not valid UTF-8 SHALL be read as code page 437.

#### Scenario: An old program
- **WHEN** the user opens a file that holds the bytes `C9 CD BB` and declares nothing
- **THEN** the editor shows `╔═╗`

#### Scenario: A UTF-8 file
- **WHEN** the user opens a file that holds `é` as the bytes `C3 A9`
- **THEN** the editor shows `é`

#### Scenario: A declared file with no byte above 127
- **WHEN** `qb64rust.toml` declares UTF-8, `main.bas` holds only ASCII, and the user types `é` and saves
- **THEN** the file holds the bytes `C3 A9`

#### Scenario: An old program with no byte above 127
- **WHEN** a file declares nothing and holds only ASCII, and the user opens it, types `é` and saves
- **THEN** the file holds `é` as the code page 437 byte `82`

### Requirement: A new program is UTF-8

A program made in the IDE SHALL be UTF-8, unless a `qb64rust.toml` that covers the place it is saved to declares
another encoding.

#### Scenario: Run before saving
- **WHEN** the user types `PRINT "é"` in a new program and presses F5
- **THEN** the program prints `é`

#### Scenario: A project that chose code page 437
- **WHEN** the user saves a new program with `é` in it into a folder whose `qb64rust.toml` declares code page 437
- **THEN** the file is written in code page 437

### Requirement: A new program declares UTF-8 when it needs to

When a new program first holds a character above 127 and nothing declares its encoding, the IDE SHALL put
`$STRINGS:UTF8` first in it, or `'$ENCODING:UTF8` in an include file. The cursor SHALL stay at its character, and the
status line SHALL say that the line was added. Undo SHALL take the line out, and the IDE SHALL not add it again.

#### Scenario: The first accent
- **WHEN** the user types `é` in a new program that holds only ASCII
- **THEN** the first line is `$STRINGS:UTF8`, the cursor is after the `é`, and the status line names the line

#### Scenario: ASCII only
- **WHEN** a new program holds only ASCII
- **THEN** no line is added

#### Scenario: An include file
- **WHEN** a new file was saved as `turn.bm` and the user types `é` in it
- **THEN** its first line is `'$ENCODING:UTF8`

#### Scenario: Taken out
- **WHEN** the user undoes the added line and types another `é`
- **THEN** the line is not added again

### Requirement: A save keeps the file's bytes

Opening a file and saving it SHALL give the same bytes, whatever they are, but for the line endings of a file that
mixes them. A byte order mark SHALL be kept.

#### Scenario: Every byte
- **WHEN** a file holds each of the 256 bytes, with every line ended by CR LF, and the user adds a space, deletes it
  and saves
- **THEN** the file's bytes are unchanged

### Requirement: Line endings are kept

A file SHALL be saved with the line ending it has, on new lines too. A file that mixes them SHALL be saved with the
commoner one. A new program SHALL have the system's own.

#### Scenario: A Unix file on Windows
- **WHEN** every line of a file ends with LF and the user adds a line and saves
- **THEN** every line ends with LF

#### Scenario: A Windows file
- **WHEN** every line of a file ends with CR LF and the user presses Enter in it and saves
- **THEN** every line ends with CR LF

### Requirement: A character the encoding does not hold is never replaced

When the text holds a character its encoding does not have, Save SHALL not write the file and SHALL say in the status
line which character, on which line, and that converting to UTF-8 allows it. The text SHALL be kept as other unsaved
text is.

#### Scenario: A Japanese character in a code page 437 file
- **WHEN** the user types `日` on line 3 of a code page 437 file and presses Ctrl+S
- **THEN** the file is not written, and the status line names `日`, line 3 and the conversion

### Requirement: The encoding is shown and can be chosen

The status line SHALL name the encoding of the file in front. The Encoding menu in the File menu SHALL have commands
to read the file again as code page 437 or as UTF-8. Reading again SHALL not be offered while the file has unsaved
changes.

#### Scenario: Read with the other encoding
- **WHEN** a file was read as UTF-8 and the user chooses to read it as code page 437
- **THEN** the editor shows its bytes as code page 437, and the file is not marked unsaved

### Requirement: A file can be converted

The Encoding menu SHALL have commands to convert the file to UTF-8 or to code page 437. The text SHALL stay the same
and the next save SHALL write it in the new encoding. A conversion that would lose a character SHALL be refused, with
the character and its line.

#### Scenario: To UTF-8
- **WHEN** a code page 437 file shows `╔═╗` and the user converts it to UTF-8 and saves
- **THEN** the editor still shows `╔═╗`, and the file holds it as UTF-8

#### Scenario: A character that does not fit
- **WHEN** a UTF-8 file holds `日` on line 3 and the user converts it to code page 437
- **THEN** nothing changes, and the status line names `日` and line 3

### Requirement: A converted file declares its encoding

When nothing declares the new encoding for a converted file, the conversion SHALL put the line `'$ENCODING:UTF8` or
`'$ENCODING:CP437` first in the file, or change the line it has. Undo SHALL take the line and the conversion back
together.

#### Scenario: A file on its own
- **WHEN** a file with no declaration is converted to UTF-8
- **THEN** its first line is `'$ENCODING:UTF8`, and the program prints what it printed before

#### Scenario: A project's file
- **WHEN** `qb64rust.toml` declares UTF-8 and an old file of that project is converted to UTF-8
- **THEN** no line is added

### Requirement: The server knows the encoding

The IDE SHALL tell the language server each open file's encoding, so that an error is underlined at its place.

#### Scenario: An error after an accent
- **WHEN** a UTF-8 file holds `PRINT "é" +` and nothing after the `+`
- **THEN** the underline is at the same column as with `PRINT "e" +`

### Requirement: Plain text is UTF-8

A file that is not BASIC and holds no byte above 127 SHALL be read and saved as UTF-8. One that holds such bytes SHALL be
read as UTF-8 when it is valid UTF-8, else as code page 437. This SHALL hold whatever `qb64rust.toml` declares for BASIC
files.

#### Scenario: An accent in the settings file
- **WHEN** `qb64rust.toml` holds only ASCII, and the user types `é` in it and saves
- **THEN** the file holds the bytes `C3 A9`
