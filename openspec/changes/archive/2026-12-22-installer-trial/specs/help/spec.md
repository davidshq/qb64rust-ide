# Spec Delta

## ADDED Requirements

### Requirement: An installed IDE uses its own reference

The IDE SHALL read the reference's pages from the folder that the variable `QB64RUST_REFERENCE` names; else from
its own folder's `reference\entries`; else from `docs\reference\entries` in a checkout of QB64Rust beside it.

#### Scenario: Pages in the IDE's folder
- **WHEN** the IDE's folder holds `reference\entries` with the page of `PRINT`, `QB64RUST_REFERENCE` is not set,
  and the user presses F1 on `PRINT`
- **THEN** the right panel shows that page
