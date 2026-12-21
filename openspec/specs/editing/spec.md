# editing Specification

## Purpose

The program's text in the editor: what QB64Rust's language server says about it as it is typed, and its colors.

## Requirements

### Requirement: Errors as the program is typed

The IDE SHALL show the language server's diagnostics of the open program under the text they are about, and
SHALL show the first error in the status line, as "Line <n>: <message>". When the program has no error, the
status line SHALL say "OK".

#### Scenario: A mistake is underlined
- **WHEN** the user types `PRINT (2 + 3` and stops typing
- **THEN** the text is underlined where the server reports `expected )`, and the status line shows that error
  with its line

#### Scenario: The mistake is fixed
- **WHEN** the user then types the closing `)`
- **THEN** the underline goes and the status line says "OK"

### Requirement: Completion, hover and go to definition

The IDE SHALL ask the language server for completion as a name is typed, for a hover when the pointer rests on
a word, and for the definition when the user asks for it, and SHALL show what the server answers.

#### Scenario: Completion of a SUB of the program
- **WHEN** the program has `SUB Greet` and the user types `Gre` on another line
- **THEN** a list that holds `Greet` is shown

#### Scenario: Hover of a built-in word
- **WHEN** the pointer rests on `PRINT`
- **THEN** the server's hover for `PRINT` is shown

### Requirement: Colors

The IDE SHALL show keywords, strings, numbers and comments in colors of their own.

#### Scenario: A line with each kind
- **WHEN** the program holds `PRINT "Hi"; 42 ' greet`
- **THEN** `PRINT`, `"Hi"`, `42` and `' greet` are each drawn in their kind's color

### Requirement: The server's absence is said

When `qb64rust` is not found or its language server does not start, the IDE SHALL still open and edit, and
SHALL say in the status line what is missing and how to name the compiler.

#### Scenario: No compiler
- **WHEN** the IDE starts and finds no `qb64rust`
- **THEN** the window opens, Run is disabled, and the status line names the variable `QB64RUST`
