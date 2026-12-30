# settings Specification

## Purpose

What the user can set, in a form that shows every setting, and the file behind it.

## Requirements

### Requirement: A form holds the settings

Settings in the File menu (Ctrl+,) SHALL open a form with every setting of the IDE: the colors, the size of the text,
tidying each line, what the history keeps, whether the toolbar is shown, and whether lines that include a renamed file
are changed without asking. A change SHALL hold at once and be kept for the next start, with no button to confirm it. A
button SHALL bring all of them back to what they were at the first start.

#### Scenario: A limit of the history
- **WHEN** the user types `20` for the most versions and presses Enter
- **THEN** the history keeps 20 versions of a file, from its next save on

#### Scenario: What is no number
- **WHEN** the user types `lots` for the megabytes
- **THEN** the form says what the number must be and that 250 still holds, and nothing changes

#### Scenario: Back to the first settings
- **WHEN** the user has turned tidying on and presses "Back to the First Settings"
- **THEN** tidying is off

### Requirement: The settings are in a file the user may edit

The settings SHALL be in `settings.json` in the IDE's data folder. The form SHALL change in it only what the user changed.
A value that cannot be used SHALL count as not given, and the status line SHALL name it. A file that cannot be read SHALL
NOT be written over.

#### Scenario: A key the IDE does not know
- **WHEN** the file has a key that the IDE does not know, and the user changes the colors in the form
- **THEN** that key is still in the file

#### Scenario: A file with a mistake
- **WHEN** the file is not valid JSON and the user makes the text larger
- **THEN** the text is larger, the file stays as it is, and the status line says that it could not be written
