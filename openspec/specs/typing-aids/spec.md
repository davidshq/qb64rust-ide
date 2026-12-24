# typing-aids Specification

## Purpose
What the editor does for a person as they type: it comments lines out, closes blocks, expands short words into
code, and tidies each line when asked to.

## Requirements

### Requirement: Commenting lines

Edit, Comment or Uncomment, on Ctrl+/, SHALL comment out the lines the selection touches, or the cursor's line. When each
of them that is not blank is a comment already, it SHALL take the comment marks away. One Undo SHALL take it back. A
line that QB64 reads as a command, such as `'$INCLUDE:'turn.bm'`, SHALL count as code, and SHALL be no command once
commented out.

#### Scenario: Out and in
- **WHEN** two lines are selected and the user presses Ctrl+/ twice
- **THEN** both are comments after the first press, and as they were after the second

#### Scenario: A command
- **WHEN** the cursor is on `$IF WIN THEN` and the user presses Ctrl+/
- **THEN** the line is `''$IF WIN THEN`

### Requirement: The closing line of a block

At Enter after the first line of a block that has no closing line, the IDE SHALL add that line below the cursor, in the
letter case of the block's first word, and SHALL indent the cursor's line by one level. One Undo SHALL take it back.
What the user typed before the server answered SHALL stay. Once the user has ended that line too, no closing line SHALL
be added.

#### Scenario: A loop
- **WHEN** the user types `for i = 1 to 3` and presses Enter
- **THEN** `next` is two lines below, and the cursor is in the line between, indented

#### Scenario: A block that is closed
- **WHEN** the cursor is at the end of `FOR i = 1 TO 3`, which has its `NEXT`, and the user presses Enter
- **THEN** only the new line is added

#### Scenario: Undo before the answer
- **WHEN** the user presses Enter and Undo before the server has answered
- **THEN** no closing line is added

#### Scenario: The block closed by hand
- **WHEN** the user types a loop and its `LOOP` before the server has answered the first Enter
- **THEN** no second `LOOP` is added

### Requirement: Snippets

For a word alone in its line, the completion list SHALL offer the server's snippets that start with it, the one whose
word is typed in full first. A chosen snippet SHALL be put in with the line's indent, its first place selected. Tab and
Shift+Tab SHALL go to the next place and the one before, and a name in several places SHALL be typed in all of them. Esc,
or a move of the cursor out of the place, SHALL end this and leave the text.

#### Scenario: A FUNCTION
- **WHEN** the user types `function`, Enter, `Twice`, Tab and `n`
- **THEN** the text is a FUNCTION `Twice (n)` that sets `Twice` in its last line and ends with `END FUNCTION`

#### Scenario: Inside a line
- **WHEN** the user types `DIM x AS do`
- **THEN** no snippet is offered

### Requirement: Tidying each line

With `"typing": { "tidy_lines": true }` in `settings.json`, the IDE SHALL lay out each line the user typed in, as the
formatter does, once the cursor has left it and the program has no syntax error. Without the setting it SHALL NOT. Lines
the user did not type in SHALL NOT change. One Undo SHALL take it back, and the line SHALL then stay so until it is typed
in again.

#### Scenario: Leaving a line
- **WHEN** the setting is on, the user types `if x=1 then print   x` and moves to the next line
- **THEN** the line is `If x = 1 Then Print x`

#### Scenario: By default
- **WHEN** there is no such setting and the user does the same
- **THEN** the line stays as it was typed

#### Scenario: A program with an error
- **WHEN** the setting is on and the user leaves `print 1 +`
- **THEN** it stays as typed, and is tidied after it was completed and left again

#### Scenario: A wrong value
- **WHEN** `tidy_lines` is `"yes"`
- **THEN** tidying is off, and the status line names the setting
