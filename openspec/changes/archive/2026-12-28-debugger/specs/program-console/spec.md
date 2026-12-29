# Spec Delta

## MODIFIED Requirements

### Requirement: Stop ends the program

Stop in the Run menu, on Shift+F5, SHALL end the program that was started last and runs still, and the status line SHALL
say so. The toolbar SHALL show Stop while a program that the IDE started runs. A build SHALL first end the program it
writes over. Closing the IDE SHALL end a program whose console is in the Output tab and one that runs with the debugger,
and SHALL leave one with a window of its own that was started without the debugger.

#### Scenario: A program that hangs
- **WHEN** the program is `DO: LOOP` and the user presses Shift+F5
- **THEN** it ends, the status line says that it was stopped, and Stop is gone from the toolbar

#### Scenario: Run while it runs
- **WHEN** `game.bas` runs still and the user presses F5 again
- **THEN** the running program ends, and the newly built one starts

#### Scenario: Closing the IDE
- **WHEN** a program with a window of its own runs, and the user closes the IDE
- **THEN** the program goes on if it was started with Ctrl+F5, and ends if it was started with F5
