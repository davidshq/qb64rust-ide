# help-examples Specification

## Purpose

Using an example of the help: running it, opening it as a program, and putting it into one's own, with nothing typed
over by hand.

## Requirements

### Requirement: An example runs from its page

Under each whole program on a help page, the page SHALL offer Run this example. It SHALL build and start the program from
a folder of its own, with the settings that the example needs. The open programs SHALL not change, and SHALL not be
saved by it.

#### Scenario: The first program of the tutorial
- **WHEN** the user clicks Run this example under the first program of the tutorial
- **THEN** the program is built and started, and the program in front is as it was

#### Scenario: A program for the edition next
- **WHEN** the user runs an example of a topic guide
- **THEN** it is built in the edition `next`

### Requirement: An example can be opened as a new program

Under each whole program on a help page, the page SHALL offer Open as a new program, which SHALL show it in a new tab, as
a program not yet saved.

#### Scenario: An example to change
- **WHEN** the user clicks Open as a new program
- **THEN** a new tab in front holds the example, and Save asks for its place

### Requirement: An example can be put into the program

Under each piece of BASIC code on a help page, the page SHALL offer Put it in my program. The code SHALL go under the
cursor's line, or in that line when it is empty. One Undo SHALL take it out. When the example needs the edition `next`,
the status line SHALL say so.

#### Scenario: Under the cursor's line
- **WHEN** the cursor is in the line `CLS` and the user clicks Put it in my program
- **THEN** the example's lines follow `CLS`, the cursor is at their start, and one Undo takes them out
