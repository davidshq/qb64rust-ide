# Spec Delta

## ADDED Requirements

### Requirement: The reused tab comes back as one

The tab that clicks in the tree reuse SHALL be open at the next start too, and SHALL still be the one that the next
click reuses.

#### Scenario: The next start
- **WHEN** `army.bm` is in the reused tab, and the user closes the IDE, starts it again and clicks `battle.bm` in the
  tree
- **THEN** `battle.bm` has taken the place of `army.bm`
