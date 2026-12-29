# Spec Delta

## ADDED Requirements

### Requirement: An opened folder comes back

A folder opened with Open Folder SHALL be the folder of the Files panel and of Find in Files at the next start too. When it
is gone, the IDE SHALL start as if none was opened, and the status line SHALL say so.

#### Scenario: The next start
- **WHEN** the user opened the folder `games`, closes the IDE, starts it again and opens the Files panel
- **THEN** the panel shows `games`

#### Scenario: The folder is gone
- **WHEN** `games` was deleted while the IDE was closed
- **THEN** the IDE starts with its files, and the status line says that the folder `games` is gone
