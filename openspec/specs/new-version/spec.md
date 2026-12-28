# new-version Specification

## Purpose
How a user finds out that a newer version of the IDE has been released, without the IDE sending anything unasked.

## Requirements

### Requirement: The user can ask for a new version

Check for a New Version in the Help menu SHALL say whether a newer release of the IDE exists. For a newer one it SHALL
show its version and a link to its page, which opens in the browser. The IDE SHALL not download or install it.

#### Scenario: A newer release
- **WHEN** the IDE is version 0.1.0, the latest release is 0.2.0, and the user chooses the command
- **THEN** the page beside the code names 0.2.0 and 0.1.0 and has a link to the release

#### Scenario: Up to date
- **WHEN** the IDE is version 0.10.0 and the latest release is 0.9.0 or 0.10.0
- **THEN** the page says that this is the newest version

#### Scenario: No network
- **WHEN** GitHub cannot be reached
- **THEN** the page says so within 20 seconds and gives the address of the releases, and the IDE stays usable meanwhile

### Requirement: Nothing is asked unless the user chooses it

The IDE SHALL ask for the latest version only when the user chooses the command. The request SHALL carry nothing about the
user, the computer or the programs beyond what any request for a web page carries.

#### Scenario: A start with a network
- **WHEN** the IDE is started and used without the command being chosen
- **THEN** it makes no request to the network for a new version
