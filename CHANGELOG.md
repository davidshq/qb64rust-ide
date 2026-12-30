# Changelog

What changed in QB64Rust IDE. Each version carries its own copy of the compiler; what changed there is in
[QB64Rust's changelog](https://github.com/davidshq/QB64Rust/blob/main/CHANGELOG.md).

## Unreleased

- **The debugger.** F5 runs a program with it: the program stops at a breakpoint (F9), where a runtime error happens, or
  with Pause. Step through the lines with F10, F11 and Shift+F11, look at the call stack and the variables, watch names,
  and change a value. Ctrl+F5 runs without the debugger.
- **The window has a new layout.** Icons at the left edge choose Files, Search, or Run and Debug. The SUBs list is the
  Outline, below the files. The toolbar can be hidden, in the View menu. A path above the code names the file's folders and
  the SUB, and the status line shows the Git branch, the errors and warnings, and the cursor's place.
- **The Files view** (Ctrl+Shift+E) shows the folder of the program. File, Open Folder keeps another folder there. A click
  shows a file in a tab that the next click uses again, and a double-click opens it to stay. Ctrl+P finds a file by its name.
  Errors, Git's changes and the program that Run starts are marked.
- **Files are made, renamed, moved, copied and deleted in the tree.** Delete puts them in the Recycle Bin. After a rename or a
  move the IDE offers to change the `$INCLUDE` lines that name the file.
- **Find in Files** (Ctrl+Shift+F) searches that folder and the open files, with their unsaved changes. **Replace** beside
  it changes every match listed, or none. The changed files stay open and unsaved, and Undo takes it back.
- A file that is not BASIC, such as `qb64rust.toml` or a `README.md`, opens as plain text: no errors, no colors, and no
  line added to it. Run saves it with the program when it is in the program's folder. A file that is not text, such as a
  picture, or that is over 50 MB does not open, and the status line says why.
- F5 leaves a larger program than before, built for the debugger. For one you give to others, use Build Only.
- Check the Installation also tries the debugger.
- The arrows beside the code fold whole blocks: a SUB, a loop, an IF, a CASE. Before, they stood beside the wrong lines.
- Going to a line in a file that was open since the last start, but not yet looked at, shows that line. Before, the
  code stayed where it was scrolled to.
- After Stop was chosen in the menu for a console program, the keys work again. Before, none did until a click in the code.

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
