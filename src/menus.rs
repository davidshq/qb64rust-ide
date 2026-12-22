//! The window's commands, their keys and the menus that hold them. Every command is in a menu (study 01 §4,
//! rule 7), and a key is bound in one place here, so that the menu shows the same key that runs it.

use gpui_kit::component::GlobalState;
use gpui_kit::component::input;
use gpui_kit::*;

actions!(
    ide,
    [
        RunProgram,
        ShowHelp,
        SaveProgram,
        SaveProgramAs,
        OpenProgram,
        NewProgram,
        Exit,
        About,
        ShowProblems,
        ShowOutput,
        ClosePanel
    ]
);

/// The key context of the panels, where Esc closes the panel. The editor is not in it, so Esc there is the editor's.
pub const PANEL_CONTEXT: &str = "IdePanel";

/// Binds the keys. Called once, before the window opens.
pub fn init(cx: &mut App) {
    bind_keys(cx);
}

/// Gives the menus to the menu bar, which reads them when it is made. `can_run` is whether a compiler was found;
/// without one, Run waits, as the toolbar's button does.
pub fn set_menus(can_run: bool, cx: &mut App) {
    GlobalState::global_mut(cx).set_app_menus(app_menus(can_run).into_iter().map(Menu::owned).collect());
}

/// The keys of the window's commands: F5 runs and F1 helps, as in QBasic and QB64's own IDE.
fn bind_keys(cx: &mut App) {
    let mac = cfg!(target_os = "macos");
    cx.bind_keys([
        // Ctrl+F5 will run without the debugger, and F5 with it (study 01 §2); until there is a debugger both run.
        // F5 is bound last, so that it is the key the menu shows.
        KeyBinding::new(if mac { "cmd-f5" } else { "ctrl-f5" }, RunProgram, None),
        KeyBinding::new("f5", RunProgram, None),
        KeyBinding::new("f1", ShowHelp, None),
        KeyBinding::new(if mac { "cmd-s" } else { "ctrl-s" }, SaveProgram, None),
        KeyBinding::new(if mac { "cmd-o" } else { "ctrl-o" }, OpenProgram, None),
        KeyBinding::new(if mac { "cmd-n" } else { "ctrl-n" }, NewProgram, None),
        KeyBinding::new("escape", ClosePanel, Some(PANEL_CONTEXT)),
    ]);
}

/// The menus, in the order of the menu bar.
pub fn app_menus(can_run: bool) -> Vec<Menu> {
    vec![
        menu(
            "File",
            vec![
                MenuItem::action("New", NewProgram),
                MenuItem::action("Open…", OpenProgram),
                MenuItem::action("Save", SaveProgram),
                MenuItem::action("Save As…", SaveProgramAs),
                MenuItem::separator(),
                MenuItem::action("Exit", Exit),
            ],
        ),
        // The editor's own commands, sent to the code, which keeps the focus while a menu is open.
        menu(
            "Edit",
            vec![
                MenuItem::action("Undo", input::Undo),
                MenuItem::action("Redo", input::Redo),
                MenuItem::separator(),
                MenuItem::action("Cut", input::Cut),
                MenuItem::action("Copy", input::Copy),
                MenuItem::action("Paste", input::Paste),
                MenuItem::action("Select All", input::SelectAll),
                MenuItem::separator(),
                MenuItem::action("Find…", input::Search),
                MenuItem::action("Replace…", input::Replace),
            ],
        ),
        menu(
            "View",
            vec![
                MenuItem::action("Problems", ShowProblems),
                MenuItem::action("Output", ShowOutput),
            ],
        ),
        menu("Run", vec![MenuItem::action("Run", RunProgram).disabled(!can_run)]),
        menu(
            "Help",
            vec![
                MenuItem::action("Help on the word", ShowHelp),
                MenuItem::separator(),
                MenuItem::action("About", About),
            ],
        ),
    ]
}

/// A menu that is not disabled.
fn menu(name: &'static str, items: Vec<MenuItem>) -> Menu {
    Menu {
        name: name.into(),
        items,
        disabled: false,
    }
}
