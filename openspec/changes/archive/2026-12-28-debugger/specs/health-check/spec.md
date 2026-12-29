# Spec Delta

## MODIFIED Requirements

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

### Requirement: The check can run without the window

Started with `--check` and the name of a file, the IDE SHALL open no window, SHALL write the same report to that file, and
SHALL end with exit code 0 when every part works and 1 otherwise.

#### Scenario: A script checks an install
- **WHEN** `qb64rust-ide.exe --check report.txt` is run after an install
- **THEN** `report.txt` lists the six parts, and the exit code is 0
