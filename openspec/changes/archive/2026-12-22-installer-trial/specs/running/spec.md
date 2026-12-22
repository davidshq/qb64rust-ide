# Spec Delta

## ADDED Requirements

### Requirement: An installed IDE uses its own compiler

The IDE SHALL use the compiler that the variable `QB64RUST` names; else the compiler in its own folder's
`qb64rust` folder; else the first `qb64rust` on `PATH`; else a release build in a checkout of QB64Rust beside it.

#### Scenario: A compiler in the IDE's folder and another on PATH
- **WHEN** the IDE's folder holds `qb64rust\qb64rust.exe`, `PATH` holds another `qb64rust`, and `QB64RUST` is not
  set
- **THEN** the IDE builds with the one in its own folder

#### Scenario: The variable still comes first
- **WHEN** `QB64RUST` names a compiler and the IDE's folder holds another
- **THEN** the IDE builds with the one `QB64RUST` names

### Requirement: A toolchain in the IDE's folder is given to the compiler

When the IDE's folder holds a `toolchain` folder, the compiler chosen is the one in the IDE's own `qb64rust`
folder, and the variable `QB64RUST_TOOLCHAIN_ROOT` is not set, the IDE SHALL start the compiler with
`QB64RUST_TOOLCHAIN_ROOT` naming that folder. Any other compiler SHALL be started without it, so that it finds its
own toolchain.

#### Scenario: A toolchain beside the IDE
- **WHEN** the IDE's folder holds `toolchain`, the variable is not set, and the user runs a program
- **THEN** the compiler builds it with that toolchain

#### Scenario: The user's own toolchain
- **WHEN** `QB64RUST_TOOLCHAIN_ROOT` is set and the IDE's folder holds `toolchain`
- **THEN** the compiler is started with the variable as the user set it

#### Scenario: Another compiler
- **WHEN** `QB64RUST` names a compiler outside the IDE's folder and the IDE's folder holds `toolchain`
- **THEN** that compiler is started without `QB64RUST_TOOLCHAIN_ROOT` from the IDE
