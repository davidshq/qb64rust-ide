# Spec Delta

## ADDED Requirements

### Requirement: Hover and completion say where a word comes from

For a word of the language, the hover and the text beside the completion list SHALL say whether it comes from QuickBASIC
4.5, QB64pe or QB64Rust, when the language server gives this.

#### Scenario: A word of QuickBASIC
- **WHEN** the pointer rests on `XOR`
- **THEN** the hover says what `XOR` does and "From QuickBASIC 4.5"
