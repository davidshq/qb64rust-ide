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
