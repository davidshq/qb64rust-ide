# Design

## Context

- **The library has the parts**: a light and a dark theme, themes from JSON, radio buttons, a switch and number boxes.
  The editor paints the semantic tokens that a provider gives it.
- **Windows says whether it is light or dark**, and tells the window when that changes.
- **The language server parses the program anyway** as the user types, so it can name each word's kind from that parse.

## Goals / Non-Goals

**Goals:** every setting can be seen and changed without knowing that there is a file; all code can be read in every
theme.

**Non-Goals:** a theme editor, a font chooser, settings of one program (step 4 has a form for `qb64rust.toml`).

## Decisions

**D1. The settings are a tab beside the code**, not a window over it. The user then sees at once what a color or a size
does to their own program. The tab is there only while it is in front, so the panel keeps its two tabs, Help and History.

**D2. A change holds at once and is written at once.** There is no OK or Cancel. "Back to the First Settings" undoes all.
A number that cannot be used is named under the boxes and is not taken.

**D3. `settings.json` stays the user's file.** The form writes only what was changed, and leaves every other key as it
is, also one that it does not know. A file that cannot be read is never written over. The change then holds until the IDE
closes, and the status line says that it could not be written.

**D4. A theme is a list of differences** from the library's light or dark theme (`src\themes.json`). So a new version of
the library brings its new colors along. A unit test checks the contrast of the code's colors and the main texts with
their background in all three themes: at least 4.5 to 1, which WCAG 2 asks of normal text (success criterion 1.4.3).

**D5. Classic blue has QuickBASIC's blue** and more colors on it. White is for the program's own names, light blue for
keywords, yellow for strings, green for numbers, cyan for comments, orange for types, lavender for functions and pink for
metacommands.

**D6. The size is that of what one reads**: the code, the output and the help. Menus and buttons follow the scale of
Windows. It goes from 8 to 48. The keys are VS Code's for its zoom: Ctrl+= and Ctrl+-.

**D7. The colors come from the server, and there is no fallback.** A list of keywords in the IDE would be the second copy
that rule 8 forbids, and it would be wrong wherever the language grows. The names of the kinds come from the server's own
legend. *Alternative:* a Tree-sitter grammar. Not taken: it is a second description of the language too.

**D8. Expand and Shrink Selection have VS Code's keys**, Shift+Alt+Right and Shift+Alt+Left. The server gives the ranges
around the cursor. The IDE takes the first one that is larger than the selection, and remembers each step, so that Shrink
goes back the same way. A selection made by hand starts anew.

## Risks / Trade-offs

- [An older `qb64rust` gives no colors] → The installer's next build carries a compiler that does. `README.md` names the
  version.
- [The colors come a moment after the text] → The server answers in about 0.1 s for a program of 5,000 lines (measured on
  2026-12-26).
- [`qb64` still borrows the JSON grammar] → The editor paints tokens only for a language that has a grammar. The borrowed
  one draws nothing.
