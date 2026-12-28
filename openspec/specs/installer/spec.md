# installer Specification

## Purpose

Installing the IDE on Windows: one file that puts the IDE, the compiler, its C++ toolchain and the reference on
a clean machine, so that a program can be written and run with nothing else installed.

## Requirements

### Requirement: It installs for one user, with no administrator prompt

The installer SHALL install for the current user only, into a folder that the user can write to, and SHALL not ask for
administrator rights. It SHALL offer a folder under the user's own profile, and the user may choose another.

#### Scenario: A user who is not an administrator
- **WHEN** the installer is run by a user who is not an administrator
- **THEN** it installs without a prompt for an administrator's password

#### Scenario: The compiler's folder can be written
- **WHEN** the installed IDE runs its first build
- **THEN** the compiler writes libqb's objects in its own folder without an error about access

#### Scenario: Another folder
- **WHEN** the user chooses `D:\Tools\QB64Rust IDE` in the installer
- **THEN** the IDE is installed there, and a program builds and runs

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

### Requirement: A folder that cannot build is refused

The installer SHALL not install into a folder whose path the C++ toolchain cannot build in. It SHALL say which character
is the reason. When the folder it would offer is such a folder, it SHALL offer another one.

#### Scenario: A folder with an ampersand
- **WHEN** the user chooses `D:\Tom & Ann\IDE`
- **THEN** the installer says that programs cannot be built in a folder with `&` in its path, and stays on that page

#### Scenario: A profile with an ampersand
- **WHEN** the user's profile folder is `C:\Users\Tom & Ann`
- **THEN** the installer offers a folder outside the profile, whose path can be built in

#### Scenario: A silent install
- **WHEN** the installer is run silently for such a folder
- **THEN** it installs nothing and ends with an error code

### Requirement: A folder with other files is refused

The installer SHALL not install into a folder that holds anything, unless it is the folder of the earlier install or holds
the IDE's program. It SHALL replace and delete no file that was in the folder before the IDE was first installed there.

#### Scenario: A folder of the user's
- **WHEN** the user types `D:\Projects`, which has a folder `guide` of the user's own
- **THEN** the installer says that the folder is not empty and stays on that page, and `guide` is as it was

#### Scenario: A silent install into such a folder
- **WHEN** the installer is run silently for `D:\Projects`
- **THEN** it installs nothing and ends with an error code

#### Scenario: Installed again after an uninstall that left files
- **WHEN** the IDE was uninstalled while it was running, its program is still in the folder, and the installer is run again
- **THEN** it installs into the same folder

### Requirement: An install over an older version keeps the user's work

Installing over an older version SHALL replace the IDE, the compiler, the toolchain and the help, in the folder of the
earlier install. A running IDE SHALL be closed first. Its open files and unsaved text SHALL be there at the next start.

#### Scenario: The IDE is running
- **WHEN** the IDE is open with unsaved text and a newer version is installed
- **THEN** the IDE is closed, the install succeeds, and the next start shows the new version with the unsaved text

#### Scenario: The first build after it
- **WHEN** the older version had built programs and the newer one is installed
- **THEN** the next build uses the new compiler's own library, and succeeds

### Requirement: The user chooses whether the IDE opens `.bas` files

The installer SHALL add the IDE to the programs that Windows offers for a `.bas` file under "Open with". It SHALL make
the IDE the program that opens `.bas` files only when the user ticks a box, which is not ticked at first. The installer
SHALL not undo a choice the user made in Windows itself.

#### Scenario: The box is left alone
- **WHEN** another program opens `.bas` files and the user installs the IDE without ticking the box
- **THEN** a double click on a `.bas` file still starts the other program, and "Open with" lists QB64Rust IDE

#### Scenario: The box is ticked
- **WHEN** no program was chosen in Windows for `.bas` files and the user ticks the box
- **THEN** a double click on a `.bas` file opens it in the IDE

#### Scenario: Uninstalled
- **WHEN** the user uninstalls the IDE
- **THEN** it is no longer listed for `.bas` files, and what opened them before the install does so again

### Requirement: The installer names its version and the compiler's

The installer, its entry in Windows' list of installed programs and the IDE's About page SHALL show the same version of
the IDE. The About page SHALL also show the version of the QB64Rust in use.

#### Scenario: About
- **WHEN** the user installs version 0.1.0 with QB64Rust 0.11.0 and chooses About in the Help menu
- **THEN** the page shows 0.1.0 for the IDE and 0.11.0 for QB64Rust

### Requirement: The licenses of what is inside are installed

The installer SHALL put the license of the IDE, and the licenses and notices of every other work inside it, into the IDE's
folder.

#### Scenario: The libraries in the IDE
- **WHEN** the IDE is installed
- **THEN** its folder holds a file that names each library built into the IDE with its license's text

### Requirement: A release holds what was tested

Each version SHALL be published as a release with the installer, the installer's SHA-256, and what changed since the last
version. The installer published SHALL be built from the release's tag, and nothing SHALL be published when a check of it
fails.

#### Scenario: A tag that does not match
- **WHEN** a tag `v0.2.0` is pushed while the IDE's version is 0.1.0
- **THEN** nothing is published
