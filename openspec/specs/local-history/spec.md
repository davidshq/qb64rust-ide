# local-history Specification

## Purpose
The earlier versions of each file, kept by the IDE without Git, so that a person can see what changed and go back.

## Requirements

### Requirement: Each save is a version

Each time the IDE writes a named file with changed text, it SHALL keep that text as a version of the file with its
date and time. Before the IDE first writes a file, or writes over a version of another program's, it SHALL keep what
is on disk. A save that changes nothing SHALL add no version.

#### Scenario: Two saves
- **WHEN** the user opens `game.bas`, changes and saves it twice
- **THEN** its history holds three versions: the one opened and the two saved

#### Scenario: Run saves too
- **WHEN** the user changes `game.bas` and presses F5
- **THEN** the text that was built is a version

#### Scenario: Nothing changed
- **WHEN** the user presses Ctrl+S twice with no change between
- **THEN** one version is added at most

### Requirement: The history is shown beside the code

History of This File in the File menu SHALL open a list of the versions of the file in front in the right panel,
newest first, each with its date and time. Choosing one SHALL show what differs between it and the text in the
editor.

#### Scenario: Compare
- **WHEN** the user chooses a version from which one line was since deleted
- **THEN** the right panel shows that line as only in the old version

#### Scenario: No version yet
- **WHEN** the file in front was never saved by the IDE
- **THEN** the panel says that versions are kept from the first save on

### Requirement: A version can be restored

Restore SHALL put a version's text in the editor as one change that Undo takes back. It SHALL not write the file: the
file is marked unsaved until the user saves it.

#### Scenario: Restore and undo
- **WHEN** the user restores yesterday's version of `game.bas` and presses Ctrl+Z
- **THEN** the text is as it was before the restore, and `game.bas` on disk was never written

### Requirement: Every version is kept at first, then one a day

The IDE SHALL keep every version of a file's last 30 days, then the last version of each day, up to 365 days. Only
days on which the file was saved SHALL count.

#### Scenario: A busy day last week
- **WHEN** a file was saved 40 times on one day a week ago
- **THEN** all 40 versions are kept

#### Scenario: Past the first days
- **WHEN** a file was saved 40 times on one day, and was saved on 30 later days
- **THEN** the last version of that day is kept, and the other 39 are not

#### Scenario: An old project
- **WHEN** a file was last saved two years ago, in 4 versions on one day
- **THEN** the 4 versions are still there

### Requirement: What the history keeps can be set

Four settings SHALL say what is kept: the days to keep every version (30), the days in all with one version a day after
that (365), the most versions of a file (no limit), and the most space for a file's versions (250 MB). When a limit
is reached, the oldest versions SHALL go first. The newest version SHALL always stay.

#### Scenario: The last 50 versions
- **WHEN** the most versions is set to 50 and a file with 50 versions is saved with a change
- **THEN** the oldest version is gone, and the new one is there

#### Scenario: No thinning
- **WHEN** both numbers of days are set to 90
- **THEN** every version of a file's last 90 days is kept, and none older but the newest

#### Scenario: Space
- **WHEN** a file's versions take more than the space that is set
- **THEN** the oldest ones go until they fit, and the newest stays even if it alone does not fit

### Requirement: The history can be turned off

With both numbers of days at 0, a save SHALL add no version. The versions already kept SHALL stay and be shown.

#### Scenario: Turned off
- **WHEN** both numbers of days are 0 and the user saves `game.bas`
- **THEN** no version is added, and the History tab says that the history is turned off

### Requirement: A wrong setting does not lose versions

When the settings cannot be read, or one of them is not a number it can be, the IDE SHALL use the default for it, and
the status line SHALL name it.

#### Scenario: A word for a number
- **WHEN** the most versions is set to `many`
- **THEN** the history has no limit of versions, and the status line names that setting

### Requirement: A history failure does not stop a save

When a version cannot be kept, the file SHALL still be saved, and the status line SHALL say that the version was not
kept and why.

#### Scenario: The history's folder cannot be written
- **WHEN** the IDE cannot write to its own folder and the user saves `game.bas`
- **THEN** `game.bas` is saved, and the status line says that no version was kept
