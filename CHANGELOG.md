# Changelog

What changed in QB64Rust IDE. Each version carries its own copy of the compiler; what changed there is in
[QB64Rust's changelog](https://github.com/davidshq/QB64Rust/blob/main/CHANGELOG.md).

## 0.1.0

The first version, for Windows 11 on 64-bit Intel and AMD processors. It carries QB64Rust 0.11.0 and its C++
toolchain, so nothing else needs to be installed.

- **Edit** programs in tabs, with colors, completion, errors as you type, rename and formatting. Unsaved text comes back
  after a restart, and each file has a history.
- **Run** with F5. A console program runs beside the code. Command lines and a scratch program are in the menus.
- **Help** with F1: the whole language reference, a tutorial and a cookbook, whose examples run with a click.
- **The installer asks where to install**, needs no administrator, and can make the IDE the program that opens `.bas`
  files. A folder in which programs cannot be built is refused, such as one with `&` in its path.
- **Help, Check the Installation** says whether each part works, and what to do when one does not.
- **Help, Check for a New Version** asks GitHub, only when you choose it.

There is no debugger yet.
