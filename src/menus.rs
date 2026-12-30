//! The window's commands, their keys and the menus that hold them. Every command is in a menu (study 01 §4,
//! rule 7), and a key is bound in one place here, so that the menu shows the same key that runs it.

use std::path::PathBuf;

use gpui_kit::component::GlobalState;
use gpui_kit::component::input;
use gpui_kit::*;

use crate::files::{Encoding, name_of};

actions!(
    ide,
    [
        RunProgram,
        RunPlain,
        BuildProgram,
        CheckProgram,
        StopProgram,
        SetArguments,
        CloseArguments,
        OwnConsole,
        ScratchProgram,
        ShowHelp,
        ShowContents,
        ShowIndex,
        SearchHelp,
        ShowTutorial,
        ShowCookbook,
        ShowTopics,
        SaveProgram,
        SaveProgramAs,
        OpenProgram,
        NewProgram,
        Exit,
        About,
        CheckInstallation,
        CheckNewVersion,
        ShowProblems,
        ShowOutput,
        ClosePanel,
        SaveAll,
        CloseTab,
        ReopenTab,
        NextTab,
        PreviousTab,
        GoToLine,
        CloseGoToLine,
        GoBack,
        GoForward,
        ShowHistory,
        ReadAsCp437,
        ReadAsUtf8,
        ConvertToCp437,
        ConvertToUtf8,
        ShowSubs,
        ShowFiles,
        OpenFolder,
        CloseFolder,
        CloseNameBox,
        DeleteFile,
        CutFile,
        CopyFile,
        PasteFile,
        Rename,
        CloseRename,
        FindUses,
        FindInFiles,
        FindFile,
        CloseFindName,
        FormatFile,
        ParameterHint,
        ToggleComment,
        NextPlace,
        PreviousPlace,
        ExpandSelection,
        ShrinkSelection,
        ShowSettings,
        LargerText,
        SmallerText,
        NormalText,
        ToggleBreakpoint,
        RemoveBreakpoints,
        ShowDebug,
        ShowSearch,
        ToggleToolbar,
        StepOver,
        StepInto,
        StepOut,
        RunToCursor,
        PauseProgram,
        StopAtErrors,
        ShowVariables,
        ShowWatch,
        WatchName,
        PreviousRow,
        NextRow,
        OpenRow,
        CloseRow,
        ChangeValue,
        CancelChange,
        StopWatching
    ]
);

/// Opens a file of the recent ones.
#[derive(Clone, PartialEq, serde::Deserialize, Action)]
#[action(namespace = ide, no_json)]
pub struct OpenRecent {
    /// The file.
    pub path: PathBuf,
}

/// The key context of the panels, where Esc closes the panel. The editor is not in it, so Esc there is the editor's.
pub const PANEL_CONTEXT: &str = "IdePanel";

/// The key context of the question for a line, where Esc closes it.
pub const GO_TO_LINE_CONTEXT: &str = "IdeGoToLine";

/// The key context of the question for a new name, where Esc closes it.
pub const RENAME_CONTEXT: &str = "IdeRename";

/// The key context of the question for a command line, where Esc closes it.
pub const ARGUMENTS_CONTEXT: &str = "IdeArguments";

/// The key context of the code while a snippet is filled in, where Tab goes to its next place.
pub const SNIPPET_CONTEXT: &str = "IdeSnippet";

/// The key context of the lists of values, where the arrows choose a row and Enter changes its value.
pub const VALUES_CONTEXT: &str = "IdeValues";

/// The key context of the box that a value is typed in, where Esc closes it.
pub const VALUE_BOX_CONTEXT: &str = "IdeValueBox";

/// The key context of the tree of files, where Enter opens the chosen one.
pub const FILES_CONTEXT: &str = "IdeFiles";

/// The key context of the box for a file's name in the tree, where Esc closes it.
pub const FILE_NAME_CONTEXT: &str = "IdeFileName";

/// The key context of the box that finds a file by its name, where Esc empties it.
pub const FIND_NAME_CONTEXT: &str = "IdeFindName";

/// What a program that runs with the debugger does, as far as the menus depend on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Debugging {
    /// There is none.
    #[default]
    No,
    /// The debugger starts it.
    Starts,
    /// It runs.
    Runs,
    /// It is stopped.
    Stopped {
        /// Whether it is in a SUB or FUNCTION, which can return.
        can_step_out: bool,
    },
}

/// What the menus depend on.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MenuState {
    /// Whether a compiler was found; without one, Run waits, as the toolbar's button does.
    pub can_run: bool,
    /// Whether a program that was started runs still.
    pub running: bool,
    /// Whether the program's console is a window of its own.
    pub own_console: bool,
    /// The recent files, the newest first.
    pub recent: Vec<PathBuf>,
    /// Whether the user opened a folder, which can be closed.
    pub folder_opened: bool,
    /// Whether a closed tab can be reopened.
    pub can_reopen: bool,
    /// Whether the file in front can be read again from the disk: it is named and has no unsaved changes.
    pub can_read_again: bool,
    /// The encoding of the file in front.
    pub encoding: Encoding,
    /// Whether any file has a breakpoint.
    pub breakpoints: bool,
    /// What the debugged program does.
    pub debugging: Debugging,
    /// Whether an error stops the program that Run runs.
    pub stops_at_errors: bool,
    /// Whether the debugged program has stopped once, which its tabs wait for.
    pub has_stopped: bool,
    /// Whether the toolbar is shown.
    pub toolbar: bool,
}

/// Binds the keys. Called once, before the window opens.
pub fn init(cx: &mut App) {
    bind_keys(cx);
}

/// Gives the menus to the menu bar, which reads them when it is made and when it is told to.
pub fn set_menus(state: &MenuState, cx: &mut App) {
    GlobalState::global_mut(cx).set_app_menus(app_menus(state).into_iter().map(Menu::owned).collect());
}

/// The keys of the window's commands: F5 runs and F1 helps, as in QBasic and QB64's own IDE.
fn bind_keys(cx: &mut App) {
    let mac = cfg!(target_os = "macos");
    cx.bind_keys([
        // As in Visual Studio, F5 runs with the debugger and Ctrl+F5 without (study 01 §2).
        KeyBinding::new("f5", RunProgram, None),
        KeyBinding::new(if mac { "cmd-f5" } else { "ctrl-f5" }, RunPlain, None),
        // Visual Studio's keys for a build, for compiling one file, and for ending the program.
        KeyBinding::new(if mac { "cmd-shift-b" } else { "ctrl-shift-b" }, BuildProgram, None),
        KeyBinding::new(if mac { "cmd-f7" } else { "ctrl-f7" }, CheckProgram, None),
        KeyBinding::new("shift-f5", StopProgram, None),
        KeyBinding::new("escape", CloseArguments, Some(ARGUMENTS_CONTEXT)),
        // The debugger's keys are Visual Studio's (design D11 of `debugger`).
        KeyBinding::new("f9", ToggleBreakpoint, None),
        KeyBinding::new("f10", StepOver, None),
        KeyBinding::new("f11", StepInto, None),
        KeyBinding::new("shift-f11", StepOut, None),
        KeyBinding::new(if mac { "cmd-f10" } else { "ctrl-f10" }, RunToCursor, None),
        KeyBinding::new("up", PreviousRow, Some(VALUES_CONTEXT)),
        KeyBinding::new("down", NextRow, Some(VALUES_CONTEXT)),
        KeyBinding::new("right", OpenRow, Some(VALUES_CONTEXT)),
        KeyBinding::new("left", CloseRow, Some(VALUES_CONTEXT)),
        KeyBinding::new("enter", ChangeValue, Some(VALUES_CONTEXT)),
        KeyBinding::new("delete", StopWatching, Some(VALUES_CONTEXT)),
        KeyBinding::new("escape", CancelChange, Some(VALUE_BOX_CONTEXT)),
        KeyBinding::new("f1", ShowHelp, None),
        KeyBinding::new(if mac { "cmd-s" } else { "ctrl-s" }, SaveProgram, None),
        KeyBinding::new(if mac { "cmd-o" } else { "ctrl-o" }, OpenProgram, None),
        KeyBinding::new(if mac { "cmd-n" } else { "ctrl-n" }, NewProgram, None),
        KeyBinding::new("escape", ClosePanel, Some(PANEL_CONTEXT)),
        KeyBinding::new("escape", CloseGoToLine, Some(GO_TO_LINE_CONTEXT)),
        KeyBinding::new(if mac { "cmd-w" } else { "ctrl-w" }, CloseTab, None),
        KeyBinding::new(if mac { "cmd-shift-t" } else { "ctrl-shift-t" }, ReopenTab, None),
        KeyBinding::new("ctrl-tab", NextTab, None),
        KeyBinding::new("ctrl-shift-tab", PreviousTab, None),
        KeyBinding::new("ctrl-g", GoToLine, None),
        // On macOS the editor moves by a word with these two, so they need others there (study 01 §8, step 8).
        KeyBinding::new("alt-left", GoBack, None),
        KeyBinding::new("alt-right", GoForward, None),
        // The keys of the code tools are VS Code's (design D1 of `code-tools`).
        KeyBinding::new(if mac { "cmd-shift-o" } else { "ctrl-shift-o" }, ShowSubs, None),
        KeyBinding::new(if mac { "cmd-shift-e" } else { "ctrl-shift-e" }, ShowFiles, None),
        KeyBinding::new(if mac { "cmd-shift-d" } else { "ctrl-shift-d" }, ShowDebug, None),
        KeyBinding::new("enter", OpenRow, Some(FILES_CONTEXT)),
        KeyBinding::new("delete", DeleteFile, Some(FILES_CONTEXT)),
        KeyBinding::new(if mac { "cmd-x" } else { "ctrl-x" }, CutFile, Some(FILES_CONTEXT)),
        KeyBinding::new(if mac { "cmd-c" } else { "ctrl-c" }, CopyFile, Some(FILES_CONTEXT)),
        KeyBinding::new(if mac { "cmd-v" } else { "ctrl-v" }, PasteFile, Some(FILES_CONTEXT)),
        KeyBinding::new("escape", CloseNameBox, Some(FILE_NAME_CONTEXT)),
        KeyBinding::new(if mac { "cmd-p" } else { "ctrl-p" }, FindFile, None),
        KeyBinding::new("escape", CloseFindName, Some(FIND_NAME_CONTEXT)),
        KeyBinding::new(if mac { "cmd-shift-f" } else { "ctrl-shift-f" }, FindInFiles, None),
        KeyBinding::new("f2", Rename, None),
        KeyBinding::new("escape", CloseRename, Some(RENAME_CONTEXT)),
        KeyBinding::new("shift-f12", FindUses, None),
        KeyBinding::new("shift-alt-f", FormatFile, None),
        KeyBinding::new(
            if mac { "cmd-shift-space" } else { "ctrl-shift-space" },
            ParameterHint,
            None,
        ),
        KeyBinding::new(if mac { "cmd-/" } else { "ctrl-/" }, ToggleComment, None),
        // VS Code's keys for the settings, the size of the text and the selection. On macOS it has others for the last two.
        KeyBinding::new(if mac { "cmd-," } else { "ctrl-," }, ShowSettings, None),
        // `+` is on the same key as `=` on a US keyboard, and on one of its own elsewhere. The menu shows the last.
        KeyBinding::new(if mac { "cmd-+" } else { "ctrl-+" }, LargerText, None),
        KeyBinding::new(if mac { "cmd-=" } else { "ctrl-=" }, LargerText, None),
        KeyBinding::new(if mac { "cmd--" } else { "ctrl--" }, SmallerText, None),
        KeyBinding::new("shift-alt-right", ExpandSelection, None),
        KeyBinding::new("shift-alt-left", ShrinkSelection, None),
    ]);
    // On macOS the editor's own Replace has that key too. The later one counts.
    if mac {
        cx.bind_keys([KeyBinding::new("cmd-shift-f", FindInFiles, Some("Input"))]);
    }
    // Bound after the editor's own Tab, and for the editor inside the context, so that these come first.
    let filling = format!("{SNIPPET_CONTEXT} > Input");
    cx.bind_keys([
        KeyBinding::new("tab", NextPlace, Some(&filling)),
        KeyBinding::new("shift-tab", PreviousPlace, Some(&filling)),
    ]);
    // The same for the arrows, which choose one of the files found.
    let finding = format!("{FIND_NAME_CONTEXT} > Input");
    cx.bind_keys([
        KeyBinding::new("up", PreviousRow, Some(&finding)),
        KeyBinding::new("down", NextRow, Some(&finding)),
    ]);
}

/// The menus, in the order of the menu bar.
pub fn app_menus(state: &MenuState) -> Vec<Menu> {
    let recent = state.recent.iter().map(|path| {
        let folder = path.parent().map_or_else(String::new, |f| f.display().to_string());
        MenuItem::action(
            format!("{}   {folder}", name_of(path)),
            OpenRecent { path: path.clone() },
        )
    });
    let recent = MenuItem::submenu(menu("Open Recent", recent.collect())).disabled(state.recent.is_empty());
    let is = |encoding| state.encoding == encoding;
    let stopped = matches!(state.debugging, Debugging::Stopped { .. });
    // With no program running, a step starts it.
    let can_step = stopped || state.can_run && state.debugging == Debugging::No;
    let encodings = MenuItem::submenu(menu(
        "Encoding",
        vec![
            MenuItem::action("Read Again as Code Page 437", ReadAsCp437)
                .checked(is(Encoding::Cp437))
                .disabled(!state.can_read_again),
            MenuItem::action("Read Again as UTF-8", ReadAsUtf8)
                .checked(is(Encoding::Utf8))
                .disabled(!state.can_read_again),
            MenuItem::separator(),
            MenuItem::action("Convert to UTF-8", ConvertToUtf8).disabled(is(Encoding::Utf8)),
            MenuItem::action("Convert to Code Page 437", ConvertToCp437).disabled(is(Encoding::Cp437)),
        ],
    ));
    vec![
        menu(
            "File",
            vec![
                MenuItem::action("New", NewProgram),
                MenuItem::action("Scratch Program", ScratchProgram),
                MenuItem::action("Open…", OpenProgram),
                recent,
                MenuItem::action("Open Folder…", OpenFolder),
                MenuItem::action("Close Folder", CloseFolder).disabled(!state.folder_opened),
                MenuItem::separator(),
                MenuItem::action("Save", SaveProgram),
                MenuItem::action("Save As…", SaveProgramAs),
                MenuItem::action("Save All", SaveAll),
                MenuItem::separator(),
                MenuItem::action("Close Tab", CloseTab),
                MenuItem::action("Reopen Closed Tab", ReopenTab).disabled(!state.can_reopen),
                MenuItem::separator(),
                MenuItem::action("History of This File", ShowHistory),
                encodings,
                MenuItem::separator(),
                MenuItem::action("Settings…", ShowSettings),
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
                MenuItem::action("Expand Selection", ExpandSelection),
                MenuItem::action("Shrink Selection", ShrinkSelection),
                MenuItem::separator(),
                MenuItem::action("Comment or Uncomment", ToggleComment),
                MenuItem::action("Rename…", Rename),
                MenuItem::action("Quick Fix…", input::ToggleCodeActions),
                MenuItem::action("Format This File", FormatFile),
                MenuItem::action("Parameter Hint", ParameterHint),
            ],
        ),
        menu(
            "Search",
            vec![
                MenuItem::action("Find…", input::Search),
                MenuItem::action("Replace…", input::Replace),
                MenuItem::action("Find in Files…", FindInFiles),
                MenuItem::action("Find All Uses", FindUses),
                MenuItem::action("Find a File…", FindFile),
                MenuItem::separator(),
                MenuItem::action("Go to Line…", GoToLine),
                MenuItem::action("Go Back", GoBack),
                MenuItem::action("Go Forward", GoForward),
            ],
        ),
        menu(
            "View",
            vec![
                MenuItem::action("Files", ShowFiles),
                MenuItem::action("Outline", ShowSubs),
                MenuItem::action("Search", ShowSearch),
                MenuItem::action("Run and Debug", ShowDebug),
                MenuItem::action("Variables", ShowVariables).disabled(!state.has_stopped),
                MenuItem::action("Watch", ShowWatch).disabled(!state.has_stopped),
                MenuItem::action("Problems", ShowProblems),
                MenuItem::action("Output", ShowOutput),
                MenuItem::separator(),
                MenuItem::action("Toolbar", ToggleToolbar).checked(state.toolbar),
                MenuItem::separator(),
                MenuItem::action("Next Tab", NextTab),
                MenuItem::action("Previous Tab", PreviousTab),
                MenuItem::separator(),
                MenuItem::action("Larger Text", LargerText),
                MenuItem::action("Smaller Text", SmallerText),
                MenuItem::action("Normal Text Size", NormalText),
            ],
        ),
        menu(
            "Run",
            vec![
                MenuItem::action("Run", RunProgram).disabled(!state.can_run),
                MenuItem::action("Run Without the Debugger", RunPlain).disabled(!state.can_run),
                MenuItem::action("Stop", StopProgram).disabled(!state.running),
                MenuItem::separator(),
                MenuItem::action("Build Only", BuildProgram).disabled(!state.can_run),
                MenuItem::action("Check Without Building", CheckProgram).disabled(!state.can_run),
                MenuItem::separator(),
                MenuItem::action("Command Line…", SetArguments),
                // Only Windows opens a window for a program's console by itself.
                MenuItem::action("Console in Its Own Window", OwnConsole)
                    .checked(state.own_console)
                    .disabled(!cfg!(windows)),
            ],
        ),
        menu(
            "Debug",
            vec![
                MenuItem::action("Continue", RunProgram).disabled(!stopped),
                MenuItem::action("Step Over", StepOver).disabled(!can_step),
                MenuItem::action("Step Into", StepInto).disabled(!can_step),
                MenuItem::action("Step Out", StepOut)
                    .disabled(state.debugging != Debugging::Stopped { can_step_out: true }),
                MenuItem::action("Run to the Cursor", RunToCursor)
                    .disabled(!state.can_run || state.debugging == Debugging::Starts),
                MenuItem::action("Pause", PauseProgram).disabled(state.debugging != Debugging::Runs),
                MenuItem::separator(),
                MenuItem::action("Breakpoint on This Line", ToggleBreakpoint),
                MenuItem::action("Remove All Breakpoints", RemoveBreakpoints).disabled(!state.breakpoints),
                MenuItem::action("Stop Where an Error Happens", StopAtErrors).checked(state.stops_at_errors),
                MenuItem::separator(),
                MenuItem::action("Watch This Name", WatchName),
            ],
        ),
        menu(
            "Help",
            vec![
                MenuItem::action("Help on the word", ShowHelp),
                MenuItem::action("Contents", ShowContents),
                MenuItem::action("Every Word, A to Z", ShowIndex),
                MenuItem::action("Search the Help…", SearchHelp),
                MenuItem::separator(),
                MenuItem::action("Tutorial", ShowTutorial),
                MenuItem::action("Cookbook", ShowCookbook),
                MenuItem::action("Topic Guides", ShowTopics),
                MenuItem::separator(),
                MenuItem::action("Check the Installation", CheckInstallation),
                MenuItem::action("Check for a New Version", CheckNewVersion),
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
