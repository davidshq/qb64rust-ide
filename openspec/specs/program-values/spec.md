# program-values Specification

## Purpose
What a stopped program's variables hold, in BASIC's terms: all of them, those the user chose to watch, and the one under
the mouse, with a way to change a value and go on.

## Requirements

### Requirement: The variables of a stopped program

While the program is stopped, the Variables tab of the right panel SHALL list the variables of the SUB or FUNCTION chosen
in the call stack, and under them the main module's, each with its name, its value and its type. An array SHALL open to
its elements, and a record to its members. What was open SHALL stay open at the next stop.

#### Scenario: In a SUB
- **WHEN** the program is stopped in a SUB with a parameter `n` and a local `total`
- **THEN** the tab lists both with their values, and the main module's variables under a heading of their own

#### Scenario: An array
- **WHEN** the user opens `A`, declared `DIM a(1 TO 3) AS SINGLE`, and steps to the next line
- **THEN** `A(1)` to `A(3)` are listed at both stops

### Requirement: A changed value stands out

A value that differs from the one at the stop before SHALL be shown in another color, and in bold.

#### Scenario: One variable changes
- **WHEN** the user steps over `n = n * 2`
- **THEN** the value of `n` stands out, and the others do not

### Requirement: Variables are shown only while they are true

While the program runs, no value SHALL be shown as current. A step SHALL not make the lists flicker.

#### Scenario: Continue
- **WHEN** the user presses F5 at a stop and the program runs on
- **THEN** the Variables tab says that the program runs, and shows no values

### Requirement: The watch list

The Watch tab of the right panel SHALL hold the names the user typed there or added with Watch This Name in the Debug
menu, each with its value at the stop: a variable, an element with constant subscripts such as `a(2)`, or a member such as
`p.x`. The list SHALL belong to the program and be kept for the next start of the IDE.

#### Scenario: A name out of sight
- **WHEN** `total` is watched and the program stops in a SUB that has no such variable, nor has the main module
- **THEN** the row says that `total` is not a variable here, and stays in the list

#### Scenario: An expression
- **WHEN** the user types `x + 1` in the Watch tab
- **THEN** the row says that Watch takes a variable, an element or a member, and not an expression yet

### Requirement: The value under the mouse

While the program is stopped, the mouse over a variable's name in the code SHALL show its value beside what it shows
otherwise.

#### Scenario: Hover
- **WHEN** the program is stopped, `total` holds 42, and the mouse rests on `total` in the code
- **THEN** a box shows `42` and the type

### Requirement: A value can be changed

A double-click on a number or a string in Variables or Watch, or Enter on its row, SHALL let the user type another value.
Enter SHALL write it to the program and Esc SHALL change nothing. A value that the variable cannot hold SHALL be refused
with the reason, and the box SHALL keep what was typed.

#### Scenario: A number
- **WHEN** the user changes `total` to 42 and continues
- **THEN** the program goes on with 42 in `total`

#### Scenario: Out of range
- **WHEN** the user types 40000 for an `INTEGER`
- **THEN** the value is unchanged, and the reason is shown
