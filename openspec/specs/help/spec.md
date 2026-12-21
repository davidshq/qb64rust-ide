# help Specification

## Purpose

The language reference's page of a word, shown beside the code, so that help is one key away.

## Requirements

### Requirement: F1 shows the word's page beside the code

F1 and the Help button SHALL show, in a pane beside the code, the page of QB64Rust's language reference that
the language server names for the word under the cursor. The page's source comments SHALL not be shown. The
pane SHALL have a button that closes it.

#### Scenario: Help on PRINT
- **WHEN** the cursor is in the word `PRINT` and the user presses F1
- **THEN** the pane beside the code shows the reference's page of `PRINT`, starting with its heading

#### Scenario: A word with no page
- **WHEN** the cursor is in a variable's name and the user presses F1
- **THEN** the pane says that no page of the reference is about that word

### Requirement: A page not found on disk gives its address

When the server names a page that is not in the folder of pages, the pane SHALL give the page's address on the
website instead.

#### Scenario: No folder of pages
- **WHEN** the folder of pages is not found and the user presses F1 on `PRINT`
- **THEN** the pane gives the address of `PRINT`'s page on the website
