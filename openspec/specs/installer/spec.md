# installer Specification

## Purpose

Installing the IDE on Windows: one file that puts the IDE, the compiler, its C++ toolchain and the reference on
a clean machine, so that a program can be written and run with nothing else installed.

## Requirements

### Requirement: It installs for one user, with no administrator prompt

The installer SHALL install for the current user only, into a folder under the user's own profile that the user
can write to, and SHALL not ask for administrator rights.

#### Scenario: A user who is not an administrator
- **WHEN** the installer is run by a user who is not an administrator
- **THEN** it installs without a prompt for an administrator's password

#### Scenario: The compiler's folder can be written
- **WHEN** the installed IDE runs its first build
- **THEN** the compiler writes libqb's objects in its own folder without an error about access

### Requirement: It installs with no network

The installer SHALL carry everything the IDE needs to build and run a program, the C++ toolchain included, and
SHALL download nothing.

#### Scenario: A machine with no network
- **WHEN** the installer runs on a clean Windows with no network, and the user then runs `PRINT "Hello, world!"`
  in the installed IDE
- **THEN** the program builds and runs

### Requirement: A Start menu entry starts the IDE

The installer SHALL add an entry named "QB64Rust IDE" to the user's Start menu that starts the installed IDE.

#### Scenario: Started from the Start menu
- **WHEN** the user chooses "QB64Rust IDE" in the Start menu after an install
- **THEN** the IDE's window opens with Run enabled

### Requirement: An uninstall removes what the install and the builds put there

Uninstalling SHALL remove the IDE's folder, including the objects the compiler built in it and a toolchain the
install put there, and the Start menu entry. It SHALL not remove the user's programs.

#### Scenario: Uninstall after a build
- **WHEN** the user has built a program in the installed IDE and then uninstalls it
- **THEN** the IDE's folder and its Start menu entry are gone, and the program's `.bas` file is still there

### Requirement: The installer carries the help

The installer SHALL put QB64Rust's language reference and its guide in the IDE's folder, from the same release of
QB64Rust as the compiler, so that the Help tab works with no network.

#### Scenario: The tutorial with no network
- **WHEN** the IDE is installed on a machine with no network and the user chooses Tutorial in the Help menu
- **THEN** the tutorial's chapters are listed and open with their pictures
