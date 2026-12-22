# Design

## Context

See proposal.md for why. The window is one view, `Ide` in `src\app.rs` (729 lines), which holds the program's
state, its commands and its layout together: a toolbar, an `h_resizable` of the editor and the help pane, a
list of problems under it, and the status line. `Ide::new` finds `qb64rust`, starts `qb64rust lsp` and writes
the untitled file, so a test cannot build the window without those. Save and Open call gpui's
`prompt_for_new_path` and `prompt_for_paths`, which open the system's dialogs.

What `gpui-kit` 1.0.0 has, read in its source on 2026-12-21 (`gpui-component` 1.0.0 and `gpui-base` 1.0.0):

| Needed in step 1 | In the library |
|---|---|
| Menu bar | `menu::AppMenuBar`, "for Windows and Linux", drawn from the menus in `GlobalState::app_menus` |
| Tabs | `tab::TabBar` and `tab::Tab` |
| Panels | `resizable` (`h_resizable`, `v_resizable`), and `dock` with tab groups that can be dragged |
| Command list | `command` |
| Tree, for Files | `tree` |
| Themes | `theme`, with a registry of JSON themes |
| Undo, Redo, Cut, Copy, Paste, Select All, Find, Replace | The editor's own actions: `input::{Undo, Redo, Cut, Copy, Paste, SelectAll, Search, Replace}` |
| Semantic tokens | `DocumentRangeSemanticTokensProvider`, already used by the stand-in colors |
| Code actions | `CodeActionProvider` |
| Rename, find all uses, the parameter hint, expanding the selection | **None.** The window draws these itself, over the server's answers |
| Headless window tests | `gpui_kit::test`: `#[gpui_kit::test]`, `find` by element id, `click`, `press`, `input`, `wait_for` (`TESTING.md`) |

QB64Rust's server already answers rename (with prepare), references, signature help, formatting, range
formatting, code actions, document symbols and folding (`crates\lsp\src\server.rs`, lines 74 to 109).

## Goals / Non-Goals

**Goals:**
- A frame that every later change of step 1 adds to without moving what is there.
- Tests of the window that run in `cargo test`, with no `qb64rust`, no file dialog and no visible window.

**Non-Goals:**
- Anything in the left panel. Its first content, the SUBs list, is change 4 of D1.
- The program's console text and input in the Output tab (change 5 of D1).
- Keeping panel sizes across runs of the IDE (the session, change 3 of D1).
- A test of the real file dialogs. The README already records how they were checked by hand.

## Decisions

**D1. Step 1 is seven changes, in this order.** Each ends in a window that is whole at its size (study §4,
rule 9). The order puts first what the others build on, then what the panel and the user put early.

| | Change | What it holds (study §6's rows) |
|---|---|---|
| 1 | `window-frame` (this) | The window's tests, the menu bar, the three panels, Problems and Output, Save As, Exit |
| 2 | `installer-trial` | A rough installer, built to measure its size and its time to install in Windows Sandbox, as the panel's desktop engineer asked (study §10). It is thrown away or kept for step 2 by what it finds |
| 3 | `files-and-session` | Tabs, go back and forward, go to line, recent programs, the session restored, work never lost, the local history, code page 437 and converting |
| 4 | `code-tools` | The SUBs list in the left panel, rename, find all uses, the parameter hint, quick fixes, format, tidying (off by default), comment and uncomment, the closing line of a block, snippets |
| 5 | `run-commands` | Build only, check without building, the command line, the program's console output and input in the Output tab, the scratch program |
| 6 | `help-and-learning` | The reference's contents, index and search, the tutorial, the cookbook, the topic guides, examples that run and go into the program, where each word comes from |
| 7 | `look-and-settings` | The light, dark and classic blue themes, font size, the IDE's own settings, expanding the selection |

Changes 6 and 7 need answers from QB64Rust first: where each word comes from, the lists of examples and guides,
and `textDocument/selectionRange` (QB64Rust's `docs\studies\73-ide.md` §3). The stand-in colors go when QB64Rust
answers `textDocument/semanticTokens`, in whichever change comes after it. This table is written into study §8.
*Alternative:* one change for all of step 1. Not taken: about ten sessions of tasks in one list, and nothing to
hand over between them.

**D2. The window is built from a `Setup`**, which says where the compiler and the reference are, where an
untitled program lives, and how to ask for a file. `Ide::new` reads the real ones (`find_compiler`,
`find_reference`, `untitled_path`, the system's dialogs); a test passes its own: no compiler, a temporary
folder, and a dialog that answers a path at once. With no compiler the server is not started, as today. So a
test drives the real window, its menus, panels and commands, and only the two outside programs are left out.
*Alternative:* tests that start `qb64rust lsp`. Not taken for the window's tests: they would need a built
QB64Rust beside this repo. The protocol keeps its own tests (`lsp_client::tests`).

**D3. Asking for a file goes through one small trait**, `Dialogs`, with `save_path` and `open_path`, each
returning a task that ends in an optional path. The real one calls gpui's prompts; the test one returns what
the test gave it. This is the "model tested without them" of study §10.

**D4. The menus are gpui's own, drawn by `AppMenuBar`.** The menus are built once as gpui `Menu`s of
`MenuItem::action(name, action)` and given to gpui-kit's `GlobalState::set_app_menus`, which is where
`AppMenuBar` reads them (not `cx.set_menus`, which is the system's menu bar on macOS). `AppMenuBar` draws them at the top of the window and shows each
action's key from the key bindings, so a key is written in one place. *Alternative:* menus built from
`DropdownMenu` buttons. Not taken: `AppMenuBar` already handles Alt, the arrow keys and Esc. Whether it shows
the key of every binding, and whether it draws and opens in a headless test, is checked first (task 2.1).

**D5. The panels are our own layout of `resizable` groups, not the library's `dock`.** The dock lets a user drag
any tab into any group, so Help could end up at the bottom; study §4 rule 7 and §5 give each panel one job.
The layout is an `h_resizable` of left, middle and right, the middle a `v_resizable` of the code and the bottom
panel. Each panel is open or closed, and its last size is kept in the `Ide` while the IDE runs. The bottom
panel's tabs are a `TabBar`.

**D6. The layout leaves `app.rs`.** `src\app.rs` keeps the program's state and its commands. A new
`src\layout.rs` draws the menu bar, the toolbar, the panels and the status line from that state, and
`src\menus.rs` holds the menus and the key bindings. No logic moves into the drawing.

**D7. Esc belongs to the panels.** Esc is bound in each panel's key context, not globally, because the editor
already uses Esc to close its completion list and its find bar (`input::Escape`). A panel that closes gives
the focus back to the editor's own focus handle, so the cursor stays where it was.

**D8. One Run action on two keys, until the debugger.** F5 and Ctrl+F5 both send `RunProgram`, and the Run menu
has one item, Run, shown with F5. Step 3 adds the second action and its menu item. *Alternative:* two items
now that do the same thing. Not taken: a menu that offers a choice which changes nothing.

**D9. Output is the build's text as it is.** `compiler::build` already reads the compiler's standard output and
standard error to find its messages. `Built` gains that text, and the Output tab shows it in a read-only
monospaced view. It is the whole output of one build, so its size is bounded by what the compiler prints.

**D10. Exit quits the application.** `cx.quit()` closes the window; the language server stops when its client is
dropped. Whether `LspClient` ends the child process on drop, or leaves it running, is checked in task 5.2 and
fixed there if needed.

## Risks / Trade-offs

- [`AppMenuBar` or `TabBar` may not work in a headless test] → task 2.1 tries them first. If one does not, its
  test checks the state behind it (the menus given to gpui, the open tab) and the README says what was checked
  by hand.
- [The editor may take Esc before the panel sees it] → Esc is only bound inside the panels' key contexts, which
  the editor is not in. A test presses Esc in the code and checks that no panel closes.
- [The split of `app.rs` makes this change's diff larger than its features] → the move is its own task, with no
  change of behavior, before the features. The tests written first show that nothing moved by accident.
- [The library's API may differ from what the table in Context says] → the table was read from the source, not
  run. Each task that uses a part checks it.
