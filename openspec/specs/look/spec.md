# look Specification

## Purpose

The colors of the window and the size of its text, so that everybody can read it.

## Requirements

### Requirement: The colors of the window

The window SHALL have light colors, dark colors or classic blue ones, as the settings say. Without a setting it SHALL be
light or dark as the system is, and SHALL change with it. Each color of code SHALL have a contrast of at least 4.5 to 1
with its background.

#### Scenario: Classic blue
- **WHEN** the user chooses Classic blue in the settings
- **THEN** the whole window has a blue background at once, and has it again after a restart

#### Scenario: As the system
- **WHEN** there is no setting and Windows is dark
- **THEN** the window is dark

### Requirement: The size of the text

Larger Text, Smaller Text and Normal Text Size in the View menu SHALL change the size of the code, the output and the
help. Ctrl+= and Ctrl++ SHALL be the keys of the first, and Ctrl+- that of the second. The size SHALL stay between 8 and
48, and SHALL be kept for the next start. Menus and buttons SHALL keep the size that the system gives them.

#### Scenario: Larger by key
- **WHEN** the user presses Ctrl+= twice
- **THEN** the code is two sizes larger, and the settings show the new size

#### Scenario: Back to normal
- **WHEN** the user then chooses Normal Text Size
- **THEN** the size is 13 again

#### Scenario: The smallest
- **WHEN** the size is 8 and the user presses Ctrl+-
- **THEN** it stays 8
