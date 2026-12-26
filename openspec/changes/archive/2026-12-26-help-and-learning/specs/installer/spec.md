# Spec Delta

## ADDED Requirements

### Requirement: The installer carries the help

The installer SHALL put QB64Rust's language reference and its guide in the IDE's folder, from the same release of
QB64Rust as the compiler, so that the Help tab works with no network.

#### Scenario: The tutorial with no network
- **WHEN** the IDE is installed on a machine with no network and the user chooses Tutorial in the Help menu
- **THEN** the tutorial's chapters are listed and open with their pictures
