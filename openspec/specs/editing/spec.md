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
a word, and for the definition when the user asks for it, and SHALL show what the server answers. No list SHALL be
shown once the word typed is itself one of the names, unless it is a snippet's word too.

#### Scenario: Completion of a SUB of the program
- **WHEN** the program has `SUB Greet` and the user types `Gre` on another line
- **THEN** a list that holds `Greet` is shown

#### Scenario: Enter after a whole word
- **WHEN** the user types `IF x THEN` and presses Enter
- **THEN** the cursor is in a new line

#### Scenario: Hover of a built-in word
- **WHEN** the pointer rests on `PRINT`
- **THEN** the server's hover for `PRINT` is shown

### Requirement: Colors

The IDE SHALL show the words of the language, functions, names of types, strings, numbers, comments and metacommands in
colors of their own. What each word is SHALL come from the language server. Without the server, or with one that does
not say it, the code SHALL have no colors.

#### Scenario: A line with each kind
- **WHEN** the program holds `PRINT "Hi"; 42 ' greet`
- **THEN** `PRINT`, `"Hi"`, `42` and `' greet` are each drawn in their kind's color

#### Scenario: The program's own SUB
- **WHEN** the program has a SUB `Show` and calls it
- **THEN** both are drawn in the color of functions, and a variable is drawn in the color of plain text

### Requirement: Blocks fold

An arrow beside the first line of a block SHALL fold it, and unfold it again. A folded block SHALL show its first line and
the line that closes it. Which blocks there are SHALL come from the language server. While the user types, the arrows SHALL
stay beside their lines. Without the server nothing SHALL fold.

#### Scenario: A SUB
- **WHEN** the user clicks the arrow beside `SUB Show`
- **THEN** the lines between `SUB Show` and its `END SUB` are hidden, and these two are shown

#### Scenario: A line added above
- **WHEN** a loop is folded and the user adds a line above it
- **THEN** the loop is still folded, and its arrow is beside its `FOR`

### Requirement: The server's absence is said

When `qb64rust` is not found or its language server does not start, the IDE SHALL still open and edit, and
SHALL say in the status line what is missing and how to name the compiler.

#### Scenario: No compiler
- **WHEN** the IDE starts and finds no `qb64rust`
- **THEN** the window opens, Run is disabled, and the status line names the variable `QB64RUST`

### Requirement: The status line is about the file in front

With several files open, "OK" or the first error in the status line SHALL be about the file in front, and SHALL
change when another tab comes to the front. Errors in the other open files SHALL be underlined in them.

#### Scenario: An error in the other file
- **WHEN** `turn.bm` has an error, `game.bas` has none, and the user goes from `turn.bm` to `game.bas`
- **THEN** the status line goes from the error to "OK"

### Requirement: A definition in another file opens it

Going to a definition that is in another file SHALL open that file in a tab, or bring its tab to the front, with the
cursor on the definition.

#### Scenario: A SUB in an include file
- **WHEN** the cursor is on a call of `Supply`, which `armies.bm` defines, and the user goes to its definition
- **THEN** `armies.bm` is in front with the cursor on `SUB Supply`

### Requirement: The parameter hint

After `(`, `,` or a blank is typed in a call, the IDE SHALL show the form of the SUB, FUNCTION or statement above the
line, with the current argument marked. It SHALL follow the cursor, and SHALL close when the cursor leaves the call.
Edit, Parameter Hint, on Ctrl+Shift+Space, SHALL show it at any time. Esc SHALL close it and SHALL do nothing else.

#### Scenario: The second argument
- **WHEN** the program has `SUB greet (who$, times)` and the user types `greet "Ann", `
- **THEN** `SUB greet (who$, times)` is shown with `times` marked

#### Scenario: Esc
- **WHEN** the hint is shown and the user presses Esc
- **THEN** it closes, and the text and the cursor are as they were

#### Scenario: Outside a call
- **WHEN** the hint is shown and the cursor moves to a line with no call
- **THEN** it closes

#### Scenario: Backspace
- **WHEN** no hint is shown and Backspace leaves the cursor after a blank in a call
- **THEN** no hint is shown

### Requirement: Finding all uses of a name

Search, Find All Uses, on Shift+F12, SHALL list the definition and every use of the name under the cursor, in all files
of the program, in the Find Results tab at the bottom. Each SHALL be shown with its file, its line number and the text
of its line, and a click SHALL go to it. The list SHALL hold only uses of that name, not equal words in strings,
comments or other scopes.

#### Scenario: Uses in two files
- **WHEN** the cursor is on `greet`, which is used in `game.bas` and `turn.bm`, and the user presses Shift+F12
- **THEN** Find Results lists its definition and its uses in both files

#### Scenario: Going to a use
- **WHEN** the user clicks the use in `turn.bm`
- **THEN** `turn.bm` is in front with the cursor on it

#### Scenario: Not a name
- **WHEN** the cursor is on `PRINT` and the user presses Shift+F12
- **THEN** the status line says that no uses were found, and no panel opens

#### Scenario: The code is changed before the answer
- **WHEN** the user presses Shift+F12 and types before the uses are found
- **THEN** the status line says that the code was changed meanwhile, and no uses are listed

### Requirement: A save runs the whole check

Saving a file SHALL ask the language server for its whole check of the program, whose errors SHALL be shown as those
found while typing are.

#### Scenario: An error only the whole check finds
- **WHEN** the user types `ENUM Hue` in a file with no `$EXTENSIONS` line and saves it
- **THEN** the error is underlined and is in the status line, with no build

### Requirement: Hover and completion say where a word comes from

For a word of the language, the hover and the text beside the completion list SHALL say whether it comes from QuickBASIC
4.5, QB64pe or QB64Rust, when the language server gives this.

#### Scenario: A word of QuickBASIC
- **WHEN** the pointer rests on `XOR`
- **THEN** the hover says what `XOR` does and "From QuickBASIC 4.5"

### Requirement: The selection grows to what is around it

Expand Selection (Shift+Alt+Right) SHALL select the next larger part of the program around the cursor or the selection:
the word, the expression, the statement, the statements of the block, the block with its first and last line, and at last
the file. Shrink Selection (Shift+Alt+Left) SHALL take the last step back.

#### Scenario: Step by step
- **WHEN** the cursor is at the `a` of `x = a + b` and the user expands the selection four times
- **THEN** the selection is `a`, then `a + b`, then `x = a + b`, then the whole file

#### Scenario: Back again
- **WHEN** the user then shrinks the selection four times
- **THEN** each step is taken back, and the cursor is where it was

#### Scenario: A selection by hand
- **WHEN** the user expands the selection, then changes it with Shift+Right, then shrinks it
- **THEN** it stays as the user made it
