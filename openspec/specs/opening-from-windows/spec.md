# opening-from-windows Specification

## Purpose
Opening a program file from Windows itself: by a double click, by "Open with", or by naming it when the IDE is started.

## Requirements

### Requirement: A file named at the start is opened

The IDE SHALL open each file named on its command line in a tab, beside what the session brings back, with the last one
named in front. A file that is already open SHALL not be opened twice.

#### Scenario: A double click with the IDE closed
- **WHEN** the session holds `a.bas` and the user double-clicks `b.bas`
- **THEN** the IDE starts with both open and `b.bas` in front

#### Scenario: A file that is not there
- **WHEN** the IDE is started with the name of a file that does not exist
- **THEN** it starts as without it, and the status line names the file

### Requirement: A running IDE takes the file

When an IDE is already running, a file opened from Windows SHALL open in it, its window SHALL come to the front, and no
second window SHALL stay open. When no running IDE takes the file within three seconds, it SHALL open in a window of its
own.

#### Scenario: A double click with the IDE open
- **WHEN** the IDE is running with `a.bas` and the user double-clicks `b.bas`
- **THEN** `b.bas` opens as a tab of that window, which is now in front

#### Scenario: Several files at once
- **WHEN** the user selects three `.bas` files in Explorer and opens them while the IDE is running
- **THEN** each of the three has one tab in that window

#### Scenario: No running IDE takes it
- **WHEN** no running IDE has taken the file within three seconds
- **THEN** a second window opens with the file, and the first does not open it later

### Requirement: Starting the IDE with no file is as before

An IDE started without a file while another runs SHALL open a window of its own.

#### Scenario: The Start menu, twice
- **WHEN** the IDE is running and the user chooses QB64Rust IDE in the Start menu
- **THEN** a second window opens, with its own session
