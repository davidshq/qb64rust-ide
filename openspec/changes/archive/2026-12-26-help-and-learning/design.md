# Design

## Context

- **The pages are Markdown files** in QB64Rust's `docs\reference` and `docs\guide`, which link to each other by relative
  paths. `reference.py render` writes some parts of them, between `begin generated` and `end generated` comments.
- **Programs that were run are marked.** A program that a test of QB64Rust runs stands alone in a generated part named
  `example`, `recipe`, `tutorial` or `topic`. The other blocks of code are pieces.
- **The installed IDE has the compiler's pages of the same version**, since the installer takes both from one tag.

## Goals / Non-Goals

**Goals:** who has never programmed can start the tutorial from the menu and run its first program with one click.

**Non-Goals:** pages of the IDE's own; the website's pages.

## Decisions

**D1. The IDE writes no list of the pages.** The contents are sections of the two folders' `README.md`, so a new
chapter or recipe appears by itself. The index is the reference's own list of words, and where that is missing, the
headings of the words' pages.

**D2. A link is an address inside the help, or it goes to the browser.** A path that would leave the two folders is not
followed. A link to a file that the help does not have goes to QB64Rust's website.

**D3. The search reads every page once**, at the first search, and then looks for the typed words as they are typed.
Words come first, then pages: those with the typed text in the title, those with every typed word in the title, the rest.
Each page is shown with a line that has a typed word. Enter opens the first one. *Alternative:* an index made
beforehand. Not needed: all the pages are about 1.6 MB of text.

**D4. Only a marked program can run.** Under every other block of code there is only Put it in my program. The links are
part of the page's text, under the code.

**D5. An example runs from a folder of its own** in the temporary folder. The program in front stays as it is, and is not
saved. A topic guide's programs are written for the edition `next`, so a `qb64rust.toml` that says so is written beside
them.

**D6. Put it in my program puts the code under the cursor's line**, or in that line when it is empty, as one step of Undo.
The status line says when the example needs the edition `next`.

**D7. Going back is the panel's own.** While the Help tab has the keys, Alt+Left and Alt+Right turn its pages. Elsewhere
they go through the places in the code. A page comes back where it was scrolled to.

## Risks

- *An example that waits for a key* is run as any program is, in the Output tab or in its window.
- *A page written differently in a later QB64Rust* may lose its links to run. The program is then shown as a piece, with
  Put it in my program.
