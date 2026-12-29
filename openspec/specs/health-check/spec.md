# health-check Specification

## Purpose
A page that tells a user whether everything the IDE needs is there and works, and what to do about each part that does
not, so that a failed setup does not end with a person giving up.

## Requirements

### Requirement: Check the Installation lists each part

Check the Installation in the Help menu SHALL show a page beside the code that lists the compiler, the C++ toolchain, the
language server, the debugger, the help and a small build. Each SHALL be shown as working or as failed, with where it was
found and its version where it has one.

#### Scenario: Everything works
- **WHEN** the user chooses Check the Installation in an installed IDE
- **THEN** the page shows all six as working, with the compiler's folder and version

#### Scenario: The window stays usable
- **WHEN** the small build is still running
- **THEN** the page already shows the other parts, says that the build is running, and the user can type in the code

#### Scenario: No debugger in the toolchain
- **WHEN** the toolchain has no `lldb-dap`
- **THEN** the page shows the debugger as failed with the path that was looked for, and says that Ctrl+F5 runs programs
  without it

### Requirement: Each failure says what to do

A part that failed SHALL be shown with the reason in plain words and with what the user can do about it. A part that rests
on a failed one SHALL be shown as not checked, not as failed.

#### Scenario: No toolchain
- **WHEN** the IDE's `toolchain` folder was deleted and no other toolchain is on the computer
- **THEN** the page says that the C++ toolchain is missing, that installing the IDE again brings it back, and that the build
  was not checked

#### Scenario: A folder that cannot build
- **WHEN** the toolchain is in a folder with `&` in its path
- **THEN** the page names the folder and the character, and says to install the IDE in another folder

#### Scenario: No compiler
- **WHEN** no `qb64rust` is found
- **THEN** the page says where the IDE looked, and that the toolchain, the server and the build were not checked

### Requirement: An older compiler is named

When the `qb64rust` in use is older than the one the IDE is made for, the page SHALL say so, with both versions and with
which of the IDE's commands do not work with it.

#### Scenario: QB64Rust 0.10.0
- **WHEN** the variable `QB64RUST` names a `qb64rust` of version 0.10.0 and the IDE is made for 0.11.0
- **THEN** the page shows both versions, and says that the colors of the code and Expand Selection do not work

### Requirement: The small build changes nothing of the user's

The small build SHALL build and run a program of the IDE's own in a temporary folder, SHALL remove it afterwards, and
SHALL open no window. It SHALL end after a time limit.

#### Scenario: After the check
- **WHEN** the check has ended
- **THEN** the open files, the Output tab and the user's folders are as they were

#### Scenario: A build that hangs
- **WHEN** the small build has not ended within five minutes
- **THEN** it is stopped, and the page says so

### Requirement: The check can run without the window

Started with `--check` and the name of a file, the IDE SHALL open no window, SHALL write the same report to that file, and
SHALL end with exit code 0 when every part works and 1 otherwise.

#### Scenario: A script checks an install
- **WHEN** `qb64rust-ide.exe --check report.txt` is run after an install
- **THEN** `report.txt` lists the six parts, and the exit code is 0
