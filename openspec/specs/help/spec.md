# help Specification

## Purpose

The language reference's page of a word, shown beside the code, so that help is one key away.

## Requirements

### Requirement: F1 shows the word's page beside the code

F1, the Help button and Help on the word in the Help menu SHALL show, in the right panel, the page of
QB64Rust's language reference that the language server names for the word under the cursor. The page's source
comments SHALL not be shown. The panel SHALL close with its ✕ or with Esc.

#### Scenario: Help on PRINT
- **WHEN** the cursor is in the word `PRINT` and the user presses F1
- **THEN** the right panel shows the reference's page of `PRINT`, starting with its heading

#### Scenario: A word with no page
- **WHEN** the cursor is in a variable's name and the user presses F1
- **THEN** the panel says that no page of the reference is about that word

#### Scenario: Help closed
- **WHEN** the Help panel is open and the user clicks its ✕
- **THEN** the panel closes and the code takes its width

### Requirement: A page not found on disk gives its address

When the server names a page that is not in the folder of pages, the pane SHALL give the page's address on the
website instead.

#### Scenario: No folder of pages
- **WHEN** the folder of pages is not found and the user presses F1 on `PRINT`
- **THEN** the pane gives the address of `PRINT`'s page on the website

### Requirement: An installed IDE uses its own reference

The IDE SHALL read the reference's pages from the folder that the variable `QB64RUST_REFERENCE` names; else from
its own folder's `reference\entries`; else from `docs\reference\entries` in a checkout of QB64Rust beside it. The rest
of the help SHALL come from the folders `reference` and `guide` that hold these pages or stand beside them.

#### Scenario: Pages in the IDE's folder
- **WHEN** the IDE's folder holds `reference\entries` with the page of `PRINT`, `QB64RUST_REFERENCE` is not set,
  and the user presses F1 on `PRINT`
- **THEN** the right panel shows that page

### Requirement: The Help tab holds the whole help

The Help tab SHALL show QB64Rust's language reference and its guide: the tutorial, the cookbook and the topic guides. Its
contents SHALL list them all, and SHALL be what the tab shows when no page was asked for. The Help menu SHALL open the
contents, the index, the search, the tutorial, the cookbook and the topic guides.

#### Scenario: The tutorial
- **WHEN** the user chooses Tutorial in the Help menu
- **THEN** the right panel shows the contents at the tutorial's chapters, and a click on the first one shows it with its
  pictures

#### Scenario: No help on this computer
- **WHEN** the folders of the help are not found and the user chooses Contents
- **THEN** the panel says so, and gives the address of the help on the website

### Requirement: Every word can be found from A to Z

The index SHALL list every word that has a page, by letter. The `_` or `$` that a word starts with SHALL not count.

#### Scenario: A word with a sign before it
- **WHEN** the user opens the index
- **THEN** `_PUTIMAGE` is under P, and a click on it shows its page

### Requirement: The help can be searched

The Help tab SHALL have a search box. As the user types, the tab SHALL list the words that hold the typed text, then the
pages that hold every typed word, each with a line of the page. A page with the words in its title SHALL come before one
that has them only in its text. Enter SHALL open the first of the list.

#### Scenario: A search for two words
- **WHEN** the user types `sprite flicker` in the search box
- **THEN** the recipe "Move a sprite without flicker" is the first page of the list, and Enter opens it

#### Scenario: Nothing found
- **WHEN** no word and no page has what was typed
- **THEN** the tab says that nothing in the help has this

### Requirement: Links are followed and pages can be gone back to

A click on a link to another page SHALL show that page, at the heading that the link names. A link to anywhere else
SHALL open in the browser. ◂ and ▸, and Alt+Left and Alt+Right while the Help tab has the keys, SHALL go back and
forward through the pages, each where it was scrolled to. The places in the code SHALL not change by it.

#### Scenario: Back to the contents
- **WHEN** the user scrolls the contents, opens a chapter from them and presses Alt+Left
- **THEN** the contents are shown again, scrolled to the same place

### Requirement: Help with no word under the cursor

F1 with no word at the cursor SHALL open the contents.

#### Scenario: An empty line
- **WHEN** the cursor is on an empty line and the user presses F1
- **THEN** the Help tab shows the contents
