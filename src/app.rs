//! The window's state and its commands: the server, the panels and the places the user goes to. The open files are in
//! `tabs.rs`, reading and writing them in `saving.rs`, building and running in `running.rs`, the tools that rest on the
//! language server in `tools.rs`, help while typing in `typing.rs`, the tree of files in `files_panel.rs`, what
//! the user does to its files in `files_moving.rs`, the Search view in `find_files.rs`, the box Find a File in
//! `find_name.rs`, the Help tab in `help.rs`, the debugger in `debugging.rs` and `debug_panels.rs`, the left side in
//! `side.rs`, the path above the code in `path_line.rs`, and how the rest is drawn in `layout.rs`.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use gpui_kit::component::highlighter::Diagnostic;
use gpui_kit::component::input::{InputEvent, InputState, RopeExt, TextareaState};
use gpui_kit::component::menu::AppMenuBar;
use gpui_kit::component::resizable::ResizableState;
use gpui_kit::*;
use serde_json::Value;

use crate::book::Book;
use crate::breakpoints::Breakpoints;
use crate::compiler::{self, Message};
use crate::files::{Encoding, name_of, same_path};
use crate::history::History;
use crate::lsp_client::{LspClient, path_of};
use crate::menus::{CloseGoToLine, Debugging, Exit, GoBack, GoForward, GoToLine, MenuState, ShowOutput, ShowProblems};
use crate::places::{Place, Places};
use crate::problems::AllProblems;
use crate::program::ConsoleText;
use crate::providers::StoppedAt;
use crate::run_options::RunOptions;
use crate::session::{Closed, Recent, Restored, Session, WindowPlace};
use crate::settings::Settings;
use crate::setup::Setup;
use crate::snippets::{Session as Filling, Snippets};

// Child modules, so that they reach the window's state without making it public.
#[path = "debug_panels.rs"]
mod debug_panels;
#[path = "debugging.rs"]
mod debugging;
#[path = "files_panel.rs"]
mod files_panel;
#[path = "find_files.rs"]
mod find_files;
#[path = "find_name.rs"]
mod find_name;
#[path = "help.rs"]
mod help;
#[path = "installation.rs"]
mod installation;
#[path = "layout.rs"]
mod layout;
#[path = "path_line.rs"]
mod path_line;
#[path = "running.rs"]
mod running;
#[path = "saving.rs"]
mod saving;
#[path = "selecting.rs"]
mod selecting;
#[path = "settings_form.rs"]
mod settings_form;
#[path = "side.rs"]
mod side;
#[path = "tabs.rs"]
mod tabs;
#[path = "tools.rs"]
mod tools;
#[path = "typing.rs"]
mod typing;

use debug_panels::ValuePanel;
use debugging::Doing;
#[cfg(test)]
pub use debugging::First;
use files_panel::FilesPanel;
use find_files::FindFiles;
use find_name::FindName;
use help::Help;
use running::{ArgumentsQuestion, Goal, Running};
use saving::Versions;
use settings_form::SettingsForm;
use tabs::{Jump, Tab};
use tools::{Hint, RenameQuestion, Sub};

/// The program a new window starts with.
const FIRST_PROGRAM: &str = "PRINT \"Hello, world!\"\n";

/// What the status line says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    /// Nothing to report.
    Ready,
    /// The program has no error.
    Ok,
    /// A build is under way.
    Building,
    /// The program was built and started.
    Running(String),
    /// It was started without the debugger, though that was wanted, and why.
    Undebugged(String, String),
    /// The debugger stopped it, as the line to show.
    Stopped(String),
    /// The program ended, as the line to show.
    Ended(String),
    /// The first error, as the line to show.
    Error(String),
    /// Something the IDE did that the user should know, such as a file loaded again.
    Note(String),
    /// Something outside the program went wrong, such as a file that could not be saved.
    Problem(String),
}

/// The three panels around the code, each with one job (study 01 §5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Panel {
    /// Moving around the program: Files with its Outline, Search, or Run and Debug.
    Left,
    /// What is read beside the code: Help, History, Variables and Watch.
    Right,
    /// What comes from a build: Problems and Output.
    Bottom,
}

/// The views of the left panel, each with an icon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LeftTab {
    /// The folder of the program, and the Outline: its SUBs and FUNCTIONs.
    Files,
    /// The lines with a text, or the uses of a name.
    Search,
    /// The SUBs and FUNCTIONs that a stopped program is in, and the breakpoints of all files.
    Debug,
}

impl LeftTab {
    /// The view's name.
    pub fn name(self) -> &'static str {
        match self {
            LeftTab::Files => "Files",
            LeftTab::Search => "Search",
            LeftTab::Debug => "Run and Debug",
        }
    }
}

/// The tabs of the right panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RightTab {
    /// A page of the help, or About.
    Help,
    /// The versions of the file in front.
    History,
    /// What the variables of a stopped program hold.
    Variables,
    /// What the names hold that the user chose.
    Watch,
    /// The IDE's own settings.
    Settings,
}

impl RightTab {
    /// The tabs in the order they are drawn.
    pub const ALL: [RightTab; 5] = [
        RightTab::Help,
        RightTab::History,
        RightTab::Variables,
        RightTab::Watch,
        RightTab::Settings,
    ];

    /// Whether it is shown only while a program runs with the debugger.
    pub fn is_debuggers(self) -> bool {
        matches!(self, RightTab::Variables | RightTab::Watch)
    }

    /// The tab's name.
    pub fn name(self) -> &'static str {
        match self {
            RightTab::Help => "Help",
            RightTab::History => "History",
            RightTab::Variables => "Variables",
            RightTab::Watch => "Watch",
            RightTab::Settings => "Settings",
        }
    }
}

/// The question for a line, above the code.
struct LineQuestion {
    input: Entity<InputState>,
    /// Whether what was typed is no line number.
    wrong: bool,
    _enter: Subscription,
}

/// The tabs of the bottom panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BottomTab {
    /// The last build's errors and warnings.
    Problems,
    /// Everything the last build printed.
    Output,
}

impl BottomTab {
    /// The tabs in the order they are drawn.
    pub const ALL: [BottomTab; 2] = [BottomTab::Problems, BottomTab::Output];

    /// The tab's name.
    pub fn name(self) -> &'static str {
        match self {
            BottomTab::Problems => "Problems",
            BottomTab::Output => "Output",
        }
    }
}

/// The whole window.
pub struct Ide {
    menu_bar: Entity<AppMenuBar>,
    /// The sizes of the left panel, the middle and the right panel. A closed panel stays in the group, hidden, so
    /// that it opens again at the size it had.
    columns: Entity<ResizableState>,
    /// The sizes of the code and the bottom panel.
    rows: Entity<ResizableState>,
    left_open: bool,
    right_open: bool,
    bottom_open: bool,
    /// The panels that have been given their first size: left, right, bottom. The library opens a panel that was
    /// hidden from the start at its smallest size, so the window sets its size once, the first time it opens.
    sized: [bool; 3],
    /// The size the user gave each of them, kept for the next start.
    panel_sizes: [Option<f32>; 3],
    left_tab: LeftTab,
    /// Whether the Outline below the tree is open, or only its heading.
    outline_open: bool,
    /// The sizes of the tree and the Outline.
    outline_rows: Entity<ResizableState>,
    right_tab: RightTab,
    bottom_tab: BottomTab,
    /// Where the keys go while a panel has them, so that Esc can close it.
    left_focus: FocusHandle,
    right_focus: FocusHandle,
    bottom_focus: FocusHandle,
    /// Where a command put the keys, until the next frame. The menu bar gives them back to where they were before
    /// when it closes, which is after the command.
    keys_to: Option<FocusHandle>,
    /// The open files; there is always one.
    tabs: Vec<Tab>,
    /// The index of the one in front.
    front: usize,
    /// The number of the next tab.
    next_tab: u64,
    /// Where the row of tabs is scrolled to.
    tab_scroll: ScrollHandle,
    /// The closed files that can be reopened, the last closed at the end.
    closed: Vec<Closed>,
    recent: Recent,
    /// The recent files, as last read.
    recent_files: Vec<PathBuf>,
    /// The language server all open files share.
    client: Option<Arc<LspClient>>,
    places: Places,
    go_to_line: Option<LineQuestion>,
    rename: Option<RenameQuestion>,
    files: FilesPanel,
    find_name: FindName,
    /// The SUBs and FUNCTIONs of the open programs, in the order of the list.
    subs: Vec<Rc<Sub>>,
    /// What the names of the SUBs list are to contain.
    sub_filter: Entity<InputState>,
    asking_subs: Option<Task<()>>,
    find: FindFiles,
    /// The form of the call at the cursor, while it is shown.
    hint: Option<Hint>,
    asking_hint: Option<Task<()>>,
    /// How many questions for a block's closing line are under way.
    closing: usize,
    snippets: Rc<Snippets>,
    /// The snippet whose places are being filled in, and the number of its tab.
    filling: Option<(u64, Filling)>,
    settings: Settings,
    form: SettingsForm,
    /// The question for tidy lines under way.
    tidying: Option<Task<()>>,
    /// Whether the server has refused it since its last report of errors: its answer is empty then, as for lines that
    /// are tidy. It is not asked again before the next report.
    tidy_refused: bool,
    /// The text that Undo or Redo is about to change.
    undoing: Option<SharedString>,
    /// What the server said with `window/showMessage` since the last command that asked it for a change.
    server_said: Option<String>,
    history: History,
    /// The versions in the History tab.
    versions: Option<Versions>,
    session: Session,
    /// The wait before the session is written, and when the first change since the last writing was.
    keeping: Option<Task<()>>,
    first_change: Option<Instant>,
    /// Whether the user was told that unsaved text could not be kept, so that the next close closes.
    close_anyway: bool,
    /// Whether a build is under way. The status line may say something else meanwhile.
    building: bool,
    window_place: Option<WindowPlace>,
    /// What the menus were last made from.
    menus: MenuState,
    setup: Setup,
    status: Status,
    /// What the server says is wrong, file by file.
    problems: AllProblems,
    /// The last build's messages.
    messages: Vec<Message>,
    /// Everything the last build printed; `None` before the first build.
    build_output: Option<String>,
    /// The Output tab: the build's text, then the text of the program's console.
    output: Entity<TextareaState>,
    /// The text it shows.
    output_shown: String,
    /// Whether it follows its end, as found at the first change since it was last drawn. Until it is drawn again, what
    /// is in sight is not known.
    output_follows: Option<bool>,
    /// Where a line for the program is typed.
    program_input: Entity<InputState>,
    /// The number of the program whose console it shows, or showed last, and the console's text.
    console: Option<(u64, ConsoleText)>,
    /// What the strings of the program of the last build hold.
    strings: Encoding,
    /// What the last build was for.
    goal: Goal,
    /// The programs that were started and run still, the last started at the end.
    programs: Vec<Running>,
    /// The number of the next one.
    next_program: u64,
    /// The command line and the like of each program.
    run_options: RunOptions,
    breakpoints: Breakpoints,
    /// The texts of the closed files that the list of breakpoints shows lines of, as read when it was opened.
    closed_texts: HashMap<PathBuf, String>,
    /// The texts of the open files when the program was last built for the debugger.
    built_texts: Vec<(PathBuf, SharedString)>,
    /// The line of Run to the Cursor, for the program that is built.
    run_to: Option<(PathBuf, u32)>,
    /// What Variables and Watch show.
    value_panel: ValuePanel,
    /// Where the program is stopped, for the value under the mouse.
    stopped: Rc<StoppedAt>,
    /// Whether the left and the right panel were open, and on what, before the first stop of the program that runs with
    /// the debugger. From then on its tabs are shown.
    before_stop: Option<((bool, LeftTab), (bool, RightTab))>,
    arguments: Option<ArgumentsQuestion>,
    /// The program the last build was of, whose folder the messages' files are named from.
    built: Option<PathBuf>,
    help: Help,
    /// The page of the check of the installation that is under way.
    checking: Option<String>,
    _subscriptions: Vec<Subscription>,
    _tasks: Vec<Task<()>>,
}

impl Ide {
    /// The window's view, with the server started when the compiler is found, and with the files of the last session.
    pub fn new(
        setup: Setup,
        session: Session,
        restored: Restored,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let (settings, mut problems) = Settings::open(&setup.data);
        crate::look::apply(&settings, window.appearance(), cx);
        let history = History::new(&setup.data, settings.history);
        let recent = Recent::new(&setup.data);
        let menus = MenuState::default();
        crate::menus::set_menus(&menus, cx);
        let sub_filter = cx.new(|cx| InputState::new(window, cx).placeholder("Find a SUB"));
        let filtered = cx.subscribe_in(
            &sub_filter,
            window,
            |this, _, event: &InputEvent, window, cx| match event {
                InputEvent::PressEnter { .. } => this.go_to_first_sub(window, cx),
                InputEvent::Change => cx.notify(),
                _ => {}
            },
        );
        let output = cx.new(|cx| TextareaState::new(window, cx).placeholder("No build has run yet."));
        let program_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Type a line for the program, then Enter"));
        let line_typed = cx.subscribe_in(&program_input, window, |this, _, event: &InputEvent, window, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) {
                this.type_to_program(window, cx);
            }
        });
        let run_options = RunOptions::new(&setup.data);
        let breakpoints = Breakpoints::new(&setup.data);
        let help = Help::new(Book::of(setup.reference.as_deref()), window, cx);
        let folder = restored.folder.filter(|folder| {
            let there = folder.is_dir();
            if !there {
                problems.push(format!("The folder {} is gone", name_of(folder)));
            }
            there
        });
        let mut ide = Self {
            menu_bar: AppMenuBar::new(cx),
            columns: cx.new(|_| ResizableState::default()),
            rows: cx.new(|_| ResizableState::default()),
            left_open: !restored.left_closed,
            right_open: false,
            bottom_open: false,
            sized: [false; 3],
            panel_sizes: restored.panels,
            left_tab: LeftTab::Files,
            outline_open: restored.outline_open,
            outline_rows: cx.new(|_| ResizableState::default()),
            right_tab: RightTab::Help,
            bottom_tab: BottomTab::Problems,
            left_focus: cx.focus_handle(),
            right_focus: cx.focus_handle(),
            bottom_focus: cx.focus_handle(),
            tabs: Vec::new(),
            front: 0,
            next_tab: 1,
            tab_scroll: ScrollHandle::new(),
            closed: restored.closed,
            recent_files: recent.list(),
            recent,
            client: None,
            places: Places::default(),
            go_to_line: None,
            rename: None,
            files: FilesPanel::new(folder, cx),
            find_name: FindName::new(window, cx),
            subs: Vec::new(),
            sub_filter,
            asking_subs: None,
            find: FindFiles::new(window, cx),
            hint: None,
            asking_hint: None,
            closing: 0,
            snippets: Rc::default(),
            filling: None,
            form: SettingsForm::new(&settings, window, cx),
            settings,
            tidying: None,
            tidy_refused: false,
            undoing: None,
            server_said: None,
            keys_to: None,
            history,
            versions: None,
            session,
            keeping: None,
            first_change: None,
            close_anyway: false,
            building: false,
            window_place: None,
            menus,
            setup,
            status: Status::Ready,
            problems: AllProblems::default(),
            messages: Vec::new(),
            build_output: None,
            output,
            output_shown: String::new(),
            output_follows: None,
            program_input,
            console: None,
            strings: Encoding::Cp437,
            goal: Goal::Run,
            programs: Vec::new(),
            next_program: 1,
            run_options,
            breakpoints,
            closed_texts: HashMap::new(),
            built_texts: Vec::new(),
            run_to: None,
            value_panel: ValuePanel::new(window, cx),
            stopped: Rc::default(),
            before_stop: None,
            arguments: None,
            built: None,
            help,
            checking: None,
            _subscriptions: Vec::new(),
            _tasks: Vec::new(),
        };
        let folder = restored.tabs.get(restored.front).filter(|(tab, _)| tab.named);
        let folder = folder.and_then(|(tab, _)| tab.path.parent().map(Path::to_path_buf));
        let server = ide.start_server(folder, window, cx).err();
        ide.ask_snippets(cx);
        let mut front = 0;
        problems.splice(0..0, restored.problems);
        for (ix, (state, text)) in restored.tabs.into_iter().enumerate() {
            if ix == restored.front {
                front = ide.tabs.len();
            }
            match ide.restore_tab(state, text, window, cx) {
                Ok(tab) => ide.tabs.push(tab),
                Err(why) => problems.push(why),
            }
        }
        if ide.tabs.is_empty() {
            let first = ide.new_tab(FIRST_PROGRAM, true, window, cx);
            ide.tabs.push(first);
        }
        ide.front = front.min(ide.tabs.len() - 1);
        ide._subscriptions = vec![
            filtered,
            line_typed,
            cx.observe_window_activation(window, |this, window, cx| {
                if window.is_window_active() {
                    this.look_at_disks(window, cx);
                }
            }),
            cx.observe_window_appearance(window, |this, window, cx| this.system_look_changed(window, cx)),
            cx.observe_window_bounds(window, |this, window, cx| {
                this.note_window(window);
                this.keep_soon(cx);
            }),
            // What had the keys is not shown any more, such as the box of a program that ended while a menu was open.
            cx.on_focus_lost(window, |this, window, cx| {
                this.give_keys(this.tab().editor.focus_handle(cx), window, cx);
            }),
        ];
        let this = cx.weak_entity();
        window.on_window_should_close(cx, move |_, cx| {
            this.update(cx, |ide, cx| ide.may_close(cx)).unwrap_or(true)
        });
        // The window is not laid out yet; its first keys go to the code.
        cx.defer_in(window, move |this, window, cx| {
            this.note_window(window);
            this.bring_to_front(this.front, window, cx);
            if !problems.is_empty() {
                this.say(Status::Problem(problems.join(". ")), cx);
            } else if let Some(error) = server {
                this.say(
                    Status::Problem(format!("The language server did not start: {error}")),
                    cx,
                );
            }
            this.open_what_windows_hands_over(window, cx);
        });
        ide
    }

    /// Starts `qb64rust lsp` in `folder`, else in the folder of new programs, and listens for what it sends unasked.
    /// Without a compiler there is none.
    fn start_server(
        &mut self,
        folder: Option<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> anyhow::Result<()> {
        let folder = folder
            .filter(|folder| folder.is_dir())
            .unwrap_or_else(|| self.setup.untitled_folder.clone());
        #[cfg(test)]
        let given = self.setup.server.clone();
        #[cfg(not(test))]
        let given = None;
        let client = match (given, &self.setup.compiler) {
            (Some(client), _) => client,
            (None, Some(compiler)) => {
                std::fs::create_dir_all(&folder)?;
                LspClient::start(compiler, &folder)?
            }
            (None, None) => return Ok(()),
        };
        let notifications = client.notifications.clone();
        self.client = Some(client);
        self._tasks.push(cx.spawn_in(window, async move |this, cx| {
            while let Ok((method, params)) = notifications.recv().await {
                let heard = this.update_in(cx, |this, window, cx| match method.as_str() {
                    "textDocument/publishDiagnostics" => this.show_diagnostics(&params, window, cx),
                    "qb64rust/program" => this.program_found(&params, cx),
                    "window/showMessage" => this.server_says(&params, cx),
                    _ => {}
                });
                if heard.is_err() {
                    break;
                }
            }
        }));
        Ok(())
    }

    /// Says something in the status line.
    fn say(&mut self, status: Status, cx: &mut Context<Self>) {
        self.status = status;
        cx.notify();
    }

    /// What the status line says about the file in front when nothing else is to be said: its first error, or "OK".
    fn live_status(&self) -> Status {
        if let Some(session) = self.session().filter(|session| session.shows_stop()) {
            return Status::Stopped(session.says.clone());
        }
        if !self.tab().is_basic() {
            return Status::Ready;
        }
        match &self.tab().errors {
            Some(errors) => errors.first().cloned().map_or(Status::Ok, Status::Error),
            None if self.client.is_none() && self.setup.compiler.is_none() => no_compiler(),
            None => Status::Ready,
        }
    }

    /// The server's answer to which program a file belongs to: the main file that includes it, or none.
    fn program_found(&mut self, params: &Value, cx: &mut Context<Self>) {
        let Some(ix) = self.tab_of_uri(params) else { return };
        self.tabs[ix].program = params.get("program").and_then(Value::as_str).and_then(path_of);
        self.encoding_may_have_changed(self.tabs[ix].id, cx);
        self.order_subs();
        cx.notify();
    }

    /// The index of the tab that a notification of the server is about.
    fn tab_of_uri(&self, params: &Value) -> Option<usize> {
        self.tab_of(&path_of(params.get("uri")?.as_str()?)?)
    }

    /// Puts the server's diagnostics of a file under its code, and in the status line when it is in front.
    fn show_diagnostics(&mut self, params: &Value, window: &mut Window, cx: &mut Context<Self>) {
        // They come after each parse, for the files that are not open too.
        self.subs_may_have_changed(cx);
        let found: Vec<lsp_types::Diagnostic> = params
            .get("diagnostics")
            .cloned()
            .and_then(|d| serde_json::from_value(d).ok())
            .unwrap_or_default();
        if let Some(path) = params.get("uri").and_then(Value::as_str).and_then(path_of) {
            self.problems.found(&path, &found);
            cx.notify();
        }
        // An include file may have any ending. With one that is not BASIC's it is shown as plain text.
        let Some(ix) = self.tab_of_uri(params).filter(|ix| self.tabs[*ix].is_basic()) else {
            return;
        };
        let errors = found
            .iter()
            .filter(|d| d.severity == Some(lsp_types::DiagnosticSeverity::ERROR))
            .map(|d| format!("Line {}: {}", d.range.start.line + 1, d.message))
            .collect();
        let tab = &mut self.tabs[ix];
        tab.errors = Some(errors);
        tab.sections_stale = true;
        tab.diagnostics.clone_from(&found);
        tab.editor.update(cx, |state, cx| {
            if let Some(set) = state.diagnostics_mut() {
                set.clear();
                set.extend(found.into_iter().map(Diagnostic::from));
            }
            cx.notify();
        });
        if ix == self.front
            && matches!(
                self.status,
                Status::Ready | Status::Ok | Status::Ended(_) | Status::Error(_)
            )
        {
            self.status = self.live_status();
        }
        self.ask_sections(cx);
        self.tidy_refused = false;
        self.tidy(self.tabs[ix].id, window, cx);
        cx.notify();
    }

    /// Says in the status line that a file dialog failed.
    fn dialog_failed(&mut self, error: &str, cx: &mut Context<Self>) {
        self.status = Status::Problem(format!("The file dialog failed: {error}"));
        cx.notify();
    }

    /// File, Exit: close the IDE, as the window's close button does. The language server stops when its client
    /// is dropped (`LspClient`'s `Drop`).
    fn exit(&mut self, _: &Exit, window: &mut Window, cx: &mut Context<Self>) {
        if self.may_close(cx) {
            window.remove_window();
            cx.quit();
        }
    }

    /// Whether a panel is open.
    pub fn is_open(&self, panel: Panel) -> bool {
        match panel {
            Panel::Left => self.left_open,
            Panel::Right => self.right_open,
            Panel::Bottom => self.bottom_open,
        }
    }

    /// Closes a panel, and gives the keys back to the code, its cursor where it was. Nothing else changes.
    fn close_panel(&mut self, panel: Panel, window: &mut Window, cx: &mut Context<Self>) {
        self.note_panel_sizes(cx);
        match panel {
            Panel::Left => self.left_open = false,
            Panel::Right => self.right_open = false,
            Panel::Bottom => self.bottom_open = false,
        }
        let focus = self.tab().editor.focus_handle(cx);
        focus.focus(window, cx);
        cx.notify();
    }

    /// Notes the sizes of the open panels, which are those they open with again.
    fn note_panel_sizes(&mut self, cx: &App) {
        let panels = [
            (Panel::Left, &self.columns, 0),
            (Panel::Right, &self.columns, 2),
            (Panel::Bottom, &self.rows, 1),
        ];
        for (slot, (panel, group, ix)) in panels.into_iter().enumerate() {
            let size = group.read(cx).sizes().get(ix).map(|size| f32::from(*size));
            // A panel that has not been given its first size yet has the library's.
            if self.sized[slot] && self.is_open(panel) && size.is_some_and(|size| size > 0.) {
                self.panel_sizes[slot] = size;
            }
        }
    }

    /// Opens the right panel on `tab`.
    fn open_right(&mut self, tab: RightTab, cx: &mut Context<Self>) {
        self.right_open = true;
        self.right_tab = tab;
        self.show_versions(cx);
        cx.notify();
    }

    /// Opens the bottom panel on `tab`.
    fn show_bottom(&mut self, tab: BottomTab, cx: &mut Context<Self>) {
        self.bottom_open = true;
        self.bottom_tab = tab;
        cx.notify();
    }

    /// View, Problems.
    fn show_problems(&mut self, _: &ShowProblems, _window: &mut Window, cx: &mut Context<Self>) {
        self.show_bottom(BottomTab::Problems, cx);
    }

    /// View, Output.
    fn show_output(&mut self, _: &ShowOutput, _window: &mut Window, cx: &mut Context<Self>) {
        self.show_bottom(BottomTab::Output, cx);
    }

    /// The panel sizes, for the window's tests: the columns' group (left, middle, right) and the rows' (code,
    /// bottom).
    #[cfg(test)]
    pub(crate) fn panel_groups(&self) -> (Entity<ResizableState>, Entity<ResizableState>) {
        (self.columns.clone(), self.rows.clone())
    }

    /// The file a message is about: a name is read from the folder of the program built, and a message that names no
    /// file is about that program.
    fn file_of(&self, message: &Message) -> PathBuf {
        let program = self.built.as_deref().unwrap_or(&self.tab().path);
        if message.file.is_empty() {
            return program.to_path_buf();
        }
        program
            .parent()
            .map_or_else(|| PathBuf::from(&message.file), |folder| folder.join(&message.file))
    }

    /// Whether a message is about the file in front.
    fn is_in_front(&self, message: &Message) -> bool {
        same_path(&self.file_of(message), &self.tab().path)
    }

    /// Goes to a message's line, in the file it is about. When that is not found, the cursor stays.
    fn go_to(&mut self, message: &Message, window: &mut Window, cx: &mut Context<Self>) {
        let at = (message.line.saturating_sub(1), message.column.saturating_sub(1));
        self.go_to_file(self.file_of(message), Some(at), window, cx);
    }

    /// A click on the count of errors in the status line: goes to the first one.
    fn go_to_first_error(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some((path, at)) = self.problems.first(&self.tab().path) {
            self.go_to_found(path, at, window, cx);
        }
    }

    /// Alt+Left: goes to the place before the last jump.
    fn go_back(&mut self, _: &GoBack, window: &mut Window, cx: &mut Context<Self>) {
        let here = self.here(cx);
        let place = self.places.back(here);
        self.go_to_place(place, window, cx);
    }

    /// Alt+Right: goes to the place that Go Back left.
    fn go_forward(&mut self, _: &GoForward, window: &mut Window, cx: &mut Context<Self>) {
        let here = self.here(cx);
        let place = self.places.forward(here);
        self.go_to_place(place, window, cx);
    }

    /// Goes to a remembered place, which is no jump of its own.
    fn go_to_place(&mut self, place: Option<Place>, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(place) = place {
            let jump = Jump {
                at: Some((place.line, place.column)),
                ..Jump::default()
            };
            self.open_file(place.path, jump, window, cx);
        }
    }

    /// Gives the keys to `handle`, also when the command came from the menu bar.
    fn give_keys(&mut self, handle: FocusHandle, window: &mut Window, cx: &mut Context<Self>) {
        handle.focus(window, cx);
        self.keys_to = Some(handle);
    }

    /// Ctrl+G: asks for a line above the code.
    fn ask_line(&mut self, _: &GoToLine, window: &mut Window, cx: &mut Context<Self>) {
        let lines = self.tab().editor.read(cx).text().lines_len();
        let input = cx.new(|cx| InputState::new(window, cx).placeholder(format!("Line, 1 to {lines}")));
        self.give_keys(input.focus_handle(cx), window, cx);
        let enter = cx.subscribe_in(&input, window, |this, _, event: &InputEvent, window, cx| match event {
            InputEvent::PressEnter { .. } => this.go_to_typed_line(window, cx),
            InputEvent::Change => {
                if let Some(question) = &mut this.go_to_line {
                    question.wrong = false;
                    cx.notify();
                }
            }
            _ => {}
        });
        self.rename = None;
        self.arguments = None;
        self.go_to_line = Some(LineQuestion {
            input,
            wrong: false,
            _enter: enter,
        });
        cx.notify();
    }

    /// Enter in the question for a line: goes to it, to the last line for a number past the end. What is no number
    /// keeps the question open.
    fn go_to_typed_line(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(question) = &mut self.go_to_line else { return };
        let typed = question.input.read(cx).value();
        let digits = !typed.trim().is_empty() && typed.trim().bytes().all(|b| b.is_ascii_digit());
        // A number too large for the type is past the end of any program.
        let line = digits.then(|| typed.trim().parse::<u32>().unwrap_or(u32::MAX));
        let Some(line) = line.filter(|line| *line > 0) else {
            question.wrong = true;
            cx.notify();
            return;
        };
        self.go_to_line = None;
        let from = self.here(cx);
        self.put_cursor((line - 1, 0), window, cx);
        let to = self.here(cx);
        self.places.jump(from, to);
        cx.notify();
    }

    /// Esc in the question for a line: closes it; the cursor is where it was.
    fn close_line_question(&mut self, _: &CloseGoToLine, window: &mut Window, cx: &mut Context<Self>) {
        self.go_to_line = None;
        self.tab().editor.focus_handle(cx).focus(window, cx);
        cx.notify();
    }

    /// Makes the menus again when what they depend on changed.
    fn refresh_menus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let state = MenuState {
            can_run: self.setup.compiler.is_some(),
            running: !self.programs.is_empty(),
            own_console: self.options_to_run().own_window,
            recent: self.recent_files.clone(),
            folder_opened: self.files.folder.opened().is_some(),
            can_reopen: !self.closed.is_empty(),
            can_read_again: self.can_read_again(),
            encoding: self.tab().format.encoding,
            breakpoints: self.breakpoints.files().next().is_some(),
            debugging: match self.doing() {
                None => Debugging::No,
                Some(_) if self.shows_stop() => Debugging::Stopped {
                    can_step_out: self.can_step_out(),
                },
                Some(Doing::Running) => Debugging::Runs,
                Some(_) => Debugging::Starts,
            },
            stops_at_errors: !self.options_to_run().ignore_errors,
            has_stopped: self.before_stop.is_some(),
            toolbar: self.settings.toolbar,
        };
        if state != self.menus {
            crate::menus::set_menus(&state, cx);
            self.menus = state;
            let menu_bar = self.menu_bar.clone();
            window.defer(cx, move |_, cx| menu_bar.update(cx, |bar, cx| bar.reload(cx)));
        }
    }

    /// The editor in front, for the window's tests.
    #[cfg(test)]
    pub(crate) fn editor(&self) -> &Entity<gpui_kit::component::input::EditorState> {
        &self.tab().editor
    }

    /// The file in front, for the window's tests.
    #[cfg(test)]
    pub(crate) fn path(&self) -> &Path {
        &self.tab().path
    }

    /// Gives the window a compiler, for its tests.
    #[cfg(test)]
    pub(crate) fn set_compiler(&mut self, compiler: PathBuf) {
        self.setup.compiler = Some(compiler);
    }

    /// Gives the window the help in `entries`, for its tests.
    #[cfg(test)]
    pub(crate) fn set_reference(&mut self, entries: &Path, window: &mut Window, cx: &mut Context<Self>) {
        self.help = Help::new(Book::of(Some(entries)), window, cx);
    }

    /// What the strings of the program of the last build hold, for the window's tests.
    #[cfg(test)]
    pub(crate) fn strings(&self) -> Encoding {
        self.strings
    }

    /// The program of the last build, for the window's tests.
    #[cfg(test)]
    pub(crate) fn built(&self) -> Option<&Path> {
        self.built.as_deref()
    }

    /// The text of the Output tab, for the window's tests.
    #[cfg(test)]
    pub(crate) fn output_text(&self, cx: &App) -> String {
        let shown = self.output.read(cx).value().to_string();
        assert_eq!(shown, self.output_shown);
        shown
    }

    /// The text area of the Output tab, for the window's tests.
    #[cfg(test)]
    pub(crate) fn output_area(&self) -> Entity<TextareaState> {
        self.output.clone()
    }

    /// The box under the Output tab, for the window's tests.
    #[cfg(test)]
    pub(crate) fn program_box(&self) -> Entity<InputState> {
        self.program_input.clone()
    }

    /// The index of the tab in front, for the window's tests.
    #[cfg(test)]
    pub(crate) fn front_index(&self) -> usize {
        self.front
    }

    /// The lines of the difference that the History tab shows, for the window's tests.
    #[cfg(test)]
    pub(crate) fn difference(&self, cx: &App) -> String {
        let shown = self.versions.as_ref().and_then(|versions| versions.difference.as_ref());
        let files = shown.map_or(&[][..], |state| state.read(cx).files());
        let lines = files.iter().flat_map(|file| file.source_lines());
        lines.map(|(_, line)| line.to_string()).collect::<Vec<_>>().join("\n")
    }

    /// The lines of a file's breakpoints, from 0, for the window's tests.
    #[cfg(test)]
    pub(crate) fn marked_lines(&self, path: &Path) -> Vec<u32> {
        self.breakpoints.of(path).iter().map(|mark| mark.line).collect()
    }

    /// How many versions the History tab lists, for the window's tests.
    #[cfg(test)]
    pub(crate) fn versions_listed(&self) -> usize {
        self.versions.as_ref().map_or(0, |versions| versions.rows.len())
    }

    /// Whether any file has a breakpoint, for the window's tests.
    #[cfg(test)]
    pub(crate) fn has_breakpoints(&self) -> bool {
        self.breakpoints.files().next().is_some()
    }

    /// The text of each open file with whether it is changed, for the window's tests.
    #[cfg(test)]
    pub(crate) fn open_files(&self) -> Vec<(String, String, bool)> {
        let file = |tab: &Tab| (tab.name(), tab.seen.to_string(), tab.changed());
        self.tabs.iter().map(file).collect()
    }

    /// The program's name for the title and the toolbar.
    fn program_name(&self) -> String {
        self.tab().name()
    }

    /// The encoding of the file in front, for the status line.
    fn encoding(&self) -> Encoding {
        self.tab().format.encoding
    }
}

/// A file's name without its folder.
fn short_name(file: &str) -> &str {
    file.rsplit(['/', '\\']).next().unwrap_or(file)
}

/// A message's first line with its place: "line 4: …" in the file in front, "bad.h, line 1: …" in another one.
fn message_label(message: &Message, in_front: bool) -> String {
    let first = message.text.lines().next().unwrap_or("");
    if in_front {
        format!("line {}: {first}", message.line)
    } else {
        format!("{}, line {}: {first}", short_name(&message.file), message.line)
    }
}

/// [`message_label`] for the status line, where it starts a sentence: "Line 4: …".
fn status_label(message: &Message, in_front: bool) -> String {
    let label = message_label(message, in_front);
    match label.strip_prefix("line ") {
        Some(rest) if in_front => format!("Line {rest}"),
        _ => label,
    }
}

/// The status line when no `qb64rust` was found.
fn no_compiler() -> Status {
    Status::Problem(format!(
        "qb64rust was not found: put it on PATH, or name it in the variable {}",
        compiler::COMPILER_VARIABLE
    ))
}

#[cfg(test)]
mod tests {
    // Named, not `super::*`: that would bring in gpui's own `test` macro in place of Rust's.
    use super::{short_name, status_label};
    use crate::compiler::{Message, Severity};

    /// A message of the file in front gives its line alone; one of another file, such as a C++ header, names it, so
    /// that its line is not taken for a line of the code shown.
    #[test]
    fn a_message_of_another_file_names_it() {
        let message = Message {
            file: "C:/libs/bad.h".into(),
            line: 4,
            column: 1,
            severity: Severity::Error,
            text: "expected expression\nmore".into(),
        };
        assert_eq!(status_label(&message, true), "Line 4: expected expression");
        assert_eq!(status_label(&message, false), "bad.h, line 4: expected expression");
    }

    #[test]
    fn a_name_loses_its_folder() {
        assert_eq!(short_name("C:\\games\\lib.bm"), "lib.bm");
        assert_eq!(short_name("lib/turn.bm"), "turn.bm");
        assert_eq!(short_name("a.bas"), "a.bas");
    }
}
