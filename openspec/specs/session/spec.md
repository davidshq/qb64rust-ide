# session Specification

## Purpose
What the IDE remembers from one start to the next, so that a person continues where they stopped and never loses
text they typed.

## Requirements

### Requirement: Closing the IDE never asks to save

Closing the IDE, by its close button or by Exit, SHALL never ask whether to save. It SHALL not write unsaved changes
to the user's files.

#### Scenario: Closed with unsaved changes
- **WHEN** `game.bas` has unsaved changes and the user closes the window
- **THEN** the window closes with no question, and `game.bas` on disk is unchanged

### Requirement: Unsaved changes come back

At the next start each file that had unsaved changes SHALL be open with them, marked unsaved. This SHALL hold for a
program never saved too, which stays "Untitled".

#### Scenario: A named file
- **WHEN** the IDE was closed with unsaved changes in `game.bas` and is started again
- **THEN** `game.bas` is open with those changes, marked unsaved

#### Scenario: A program never saved
- **WHEN** the IDE was closed with text in an "Untitled" program and is started again
- **THEN** the program is open with its text, F5 runs it, and Ctrl+S asks where to save it

#### Scenario: The file changed on disk meanwhile
- **WHEN** `game.bas` was changed by another program while the IDE was closed with unsaved changes in it
- **THEN** the unsaved text is shown, with the choices of a file changed in both places

#### Scenario: The file is gone
- **WHEN** `game.bas` was deleted while the IDE was closed with unsaved changes in it
- **THEN** the unsaved text is open as `game.bas`, marked unsaved

### Requirement: A crash loses at most a few seconds

The IDE SHALL keep unsaved text on disk while the user types: no later than one second after a pause in typing, and
no later than five seconds after a change while typing goes on.

#### Scenario: The IDE is killed
- **WHEN** the user types a line, waits two seconds, and the IDE is ended from the Task Manager
- **THEN** the next start shows that line

### Requirement: Work that cannot be kept is said

When unsaved text cannot be written to the IDE's own folder, the status line SHALL say so and why. Closing the window
SHALL then stop once, with that message, and a second close SHALL close it.

#### Scenario: The disk is full
- **WHEN** the unsaved text cannot be written and the user closes the window
- **THEN** the window stays open and the status line says that the changes to `game.bas` could not be kept

#### Scenario: Closed again
- **WHEN** the user then closes the window a second time
- **THEN** it closes

### Requirement: The session comes back

The next start SHALL open the files that were open, in the same order, with the same one in front, each at its
cursor and scroll position. The window SHALL have its earlier place and size, and be maximized if it was.

#### Scenario: Three files
- **WHEN** the IDE was closed with three files open, the second in front at line 200, and is started again
- **THEN** the three tabs are in the same order, and the second is in front with the cursor on line 200

#### Scenario: A file that is gone
- **WHEN** one of them, with no unsaved changes, was deleted meanwhile
- **THEN** the other two are open, and the status line names the missing file

#### Scenario: A screen that is gone
- **WHEN** the window was on a second screen that is no longer connected
- **THEN** the window opens on a screen that is there, and fits it

### Requirement: A damaged session does not stop the IDE

When the session cannot be read, the IDE SHALL start as at its first start, SHALL say so in the status line, SHALL
keep the unreadable file, and SHALL still open the unsaved text it finds.

#### Scenario: Unreadable session
- **WHEN** the session file holds broken text and two files had unsaved changes
- **THEN** the IDE opens with those two texts, and says that the session could not be read

### Requirement: Two windows of the IDE do not disturb each other

An IDE started while another runs SHALL not change the other's session or unsaved text. Unsaved text that either of
them leaves SHALL be open at a later start.

#### Scenario: A second IDE
- **WHEN** an IDE has `game.bas` open and a second IDE is started
- **THEN** the second starts without `game.bas`, and the first keeps its session

#### Scenario: The second leaves unsaved text
- **WHEN** both are closed, the second with unsaved text, and one IDE is started
- **THEN** it opens the first one's session and the second one's unsaved text

#### Scenario: One of them changed a file that both have open
- **WHEN** both are closed with `game.bas` open, only the second with unsaved changes in it, and one IDE is started
- **THEN** `game.bas` is open once, with those changes

#### Scenario: Both leave unsaved text of one file
- **WHEN** both are closed with different unsaved changes in `game.bas`, and one IDE is started
- **THEN** `game.bas` is open once with the first one's text, the second one's text is in an "Untitled" tab, and the
  status line says so

### Requirement: The IDE's own data stays on this computer

The session, the unsaved text and the local history SHALL be kept in a folder of the IDE's own in the user's local
application data, and SHALL not be sent anywhere. An uninstall SHALL leave that folder.

#### Scenario: Uninstalled and installed again
- **WHEN** the user uninstalls the IDE with unsaved text in it and installs it again
- **THEN** the first start opens the unsaved text

### Requirement: An opened folder comes back

A folder opened with Open Folder SHALL be the folder of the Files panel and of Find in Files at the next start too. When it
is gone, the IDE SHALL start as if none was opened, and the status line SHALL say so.

#### Scenario: The next start
- **WHEN** the user opened the folder `games`, closes the IDE, starts it again and opens the Files panel
- **THEN** the panel shows `games`

#### Scenario: The folder is gone
- **WHEN** `games` was deleted while the IDE was closed
- **THEN** the IDE starts with its files, and the status line says that the folder `games` is gone

### Requirement: The reused tab comes back as one

The tab that clicks in the tree reuse SHALL be open at the next start too, and SHALL still be the one that the next
click reuses.

#### Scenario: The next start
- **WHEN** `army.bm` is in the reused tab, and the user closes the IDE, starts it again and clicks `battle.bm` in the
  tree
- **THEN** `battle.bm` has taken the place of `army.bm`
