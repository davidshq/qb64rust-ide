# Design

How a built program behaves when its console is a pipe was measured with `qb64rust` 0.11.0 on Windows, on 2026-12-26.

## Context

- **The executable says whether it has a console.** On Windows its header names the subsystem: 3 for a program with
  `$CONSOLE` or `$CONSOLE:ONLY`, 2 for one with only a window. On Linux and macOS nothing says so.
- **On a pipe a program behaves well.** Its text arrives line by line, `LINE INPUT` reads what is sent, the exit code
  comes through, and at the end it prints "Press any key to continue" without waiting. `CLS` prints a form feed.
- **`-z -w` checks a program** without the C++ compiler, with the warnings about likely mistakes. It still writes the
  program's C++, beside the source unless `-o` names another folder.
- **Windows locks the file of a running program**, so a build over it fails.

## Goals / Non-Goals

**Goals:** a console program's text stays readable after it ended; a program that hangs can be ended from the IDE.

**Non-Goals:** colors, `LOCATE` and single keys (`INKEY$`) in the Output tab. A program that needs them uses its own
window.

## Decisions

**D1. Three commands, one way.** Run, Build Only and Check save the program's changed files first, as Run did. The
language server already shows errors while the user types. Check adds the warnings and reads the files as the compiler
does. The keys Ctrl+Shift+B and Ctrl+F7 are Visual Studio's for building and for compiling one file.

**D2. A check writes to a folder of its own** in the temporary folder, removed at once. It does not find errors in a
library's C++ header, since no C++ is compiled.

**D3. A console program runs in the Output tab.** It has no console window. The tab opens at its start, and the box under
the text has the keys, since such a program often asks something first. When the program ends, the keys go back to the
code. Where nothing says whether a program has a console, the tab opens at its first text. *Alternative:* a terminal
emulator in the panel. Not taken now: a large part for programs that have their own window to use.

**D4. The text is read as UTF-8 where it is that, else as code page 437**, line by line. So nothing has to say which
strings the program has. What the user types is sent as UTF-8 when QB64Rust says that the program's strings are
UTF-8 (`strings` in the answer of `qb64rust/declaredEncoding`, newer than 0.10.0), else as code page 437, and a character outside it is refused with a message. The typed line is shown, as a console shows it.

**D5. The Output tab shows one program.** A console program that starts ends the one before it. The last million bytes
of its text are kept. A build of a program ends it first when it runs still, because of the lock. Closing the IDE ends a
program whose console is in it; one with its own window goes on.

**D6. The command line and the console choice belong to a program**, and are kept in `programs.json` in the IDE's data
folder, not beside the source. The toolbar shows the command line, so that it is not forgotten there. On Windows the
program gets it as typed. Enter only keeps it: F5 is the one key that runs.

**D7. The scratch program is one file**, `scratch\scratch.bas` in the data folder. The IDE writes it a second after the last
change, with the session, so it never asks. Save As makes it a file of its own, and the next Scratch Program starts from
what the old file holds. When another program changed the file, nothing is written over it, and the usual question
comes.

**D8. The Output tab is a read-only text area**, so its text can be selected and copied. New text keeps the selection.
The view follows the end only while the end is in sight.

## Risks

- *A program that prints a prompt and asks for one key* (`INPUT$(1)`, `SLEEP`) gets it only after Enter. Console in Its Own
  Window helps.
- *A program that is stopped* has no chance to close its files.
