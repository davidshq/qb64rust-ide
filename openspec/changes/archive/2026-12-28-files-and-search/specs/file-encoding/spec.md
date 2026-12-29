# Spec Delta

## ADDED Requirements

### Requirement: Plain text is UTF-8

A file that is not BASIC and holds no byte above 127 SHALL be read and saved as UTF-8. One that holds such bytes SHALL be
read as UTF-8 when it is valid UTF-8, else as code page 437. This SHALL hold whatever `qb64rust.toml` declares for BASIC
files.

#### Scenario: An accent in the settings file
- **WHEN** `qb64rust.toml` holds only ASCII, and the user types `é` in it and saves
- **THEN** the file holds the bytes `C3 A9`
