# Spec Delta

## MODIFIED Requirements

### Requirement: Run builds and starts the program

F5, the Run button and Run in the Run menu SHALL save the program, build it with `qb64rust` into an executable beside its
file, and start that executable in the program's folder with the debugger. Ctrl+F5 and Run Without the Debugger in the
Run menu SHALL do the same without it. While the build runs, the status line SHALL say so and Run SHALL not start a
second build. While the program is stopped by the debugger, F5 SHALL continue it and build nothing.

#### Scenario: A program that builds
- **WHEN** the program is `PRINT "Hello, world!"` and the user presses F5
- **THEN** the status line says "Building…", then "Running <name>", and the program's window opens

#### Scenario: Run pressed twice
- **WHEN** the user presses F5 again while a build runs
- **THEN** no second build starts

#### Scenario: Ctrl+F5
- **WHEN** the program has a breakpoint on its first line and the user presses Ctrl+F5
- **THEN** it is built and started, and does not stop there

#### Scenario: F5 at a stop
- **WHEN** the program is stopped at a breakpoint and the user presses F5
- **THEN** nothing is built, and the program goes on
