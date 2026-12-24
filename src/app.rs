//! The window's state and its commands: the server, builds, help, the panels and the places the user goes to. The
//! open files are in `tabs.rs`, reading and writing them in `saving.rs`, the tools that rest on the language server in
//! `tools.rs`, help while typing in `typing.rs`, and how it is drawn in `layout.rs`.

use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use gpui_kit::component::highlighter::Diagnostic;
use gpui_kit::component::input::{InputEvent, InputState, RopeExt};
use gpui_kit::component::menu::AppMenuBar;
use gpui_kit::component::resizable::ResizableState;
use gpui_kit::*;
use serde_json::Value;

use crate::compiler::{self, Message, Severity};
use crate::files::{Encoding, name_of, same_path};
use crate::history::History;
use crate::lsp_client::{LspClient, path_of};
use crate::menus::{
    About, CloseGoToLine, Exit, GoBack, GoForward, GoToLine, MenuState, RunProgram, ShowHelp, ShowOutput, ShowProblems,
};
use crate::places::{Place, Places};
use crate::session::{Closed, Recent, Restored, Session, WindowPlace};
use crate::setup::Setup;
use crate::snippets::{Session as Filling, Snippets};

// Child modules, so that they reach the window's state without making it public.
#[path = "layout.rs"]
mod layout;
#[path = "saving.rs"]
mod saving;
#[path = "tabs.rs"]
mod tabs;
#[path = "tools.rs"]
mod tools;
#[path = "typing.rs"]
mod typing;

use saving::Versions;
use tabs::{Jump, Tab};
use tools::{Hint, RenameQuestion, Sub, Uses};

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
    /// The program ended, as the line to show.
    Ended(String),
    /// The first error, as the line to show.
    Error(String),
    /// Something the IDE did that the user should know, such as a file loaded again.
    Note(String),
    /// Something outside the program went wrong, such as a file that could not be saved.
    Problem(String),
}

/// A page of the language reference shown beside the code.
pub struct HelpPage {
    /// The word it is about.
    pub title: SharedString,
    /// Its text, Markdown.
    pub text: SharedString,
}

/// The three panels around the code, each with one job (study 01 §5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Panel {
    /// Moving around the program: the SUBs list.
    Left,
    /// What is read beside the code: Help and History.
    Right,
    /// Lists and the program's output: Problems, Output and Find Results.
    Bottom,
}

/// The tabs of the right panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RightTab {
    /// A page of the language reference, or About.
    Help,
    /// The versions of the file in front.
    History,
}

impl RightTab {
    /// The tabs in the order they are drawn.
    pub const ALL: [RightTab; 2] = [RightTab::Help, RightTab::History];

    /// The tab's name.
    pub fn name(self) -> &'static str {
        match self {
            RightTab::Help => "Help",
            RightTab::History => "History",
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
    /// The uses of a name.
    FindResults,
}

impl BottomTab {
    /// The tabs in the order they are drawn.
    pub const ALL: [BottomTab; 3] = [BottomTab::Problems, BottomTab::Output, BottomTab::FindResults];

    /// The tab's name.
    pub fn name(self) -> &'static str {
        match self {
            BottomTab::Problems => "Problems",
            BottomTab::Output => "Output",
            BottomTab::FindResults => "Find Results",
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
    /// The SUBs and FUNCTIONs of the open programs, in the order of the list.
    subs: Vec<Rc<Sub>>,
    /// What the names of the SUBs list are to contain.
    sub_filter: Entity<InputState>,
    asking_subs: Option<Task<()>>,
    /// The uses last looked for.
    uses: Option<Uses>,
    /// The form of the call at the cursor, while it is shown.
    hint: Option<Hint>,
    asking_hint: Option<Task<()>>,
    /// How many questions for a block's closing line are under way.
    closing: usize,
    snippets: Rc<Snippets>,
    /// The snippet whose places are being filled in, and the number of its tab.
    filling: Option<(u64, Filling)>,
    /// Whether each line is tidied when the cursor leaves it, as `settings.json` says.
    tidies: bool,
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
    /// The last build's messages.
    messages: Vec<Message>,
    /// Everything the last build printed; `None` before the first build.
    build_output: Option<SharedString>,
    /// The program the last build was of, whose folder the messages' files are named from.
    built: Option<PathBuf>,
    help: Option<HelpPage>,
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
        let (history, mut problems) = History::open(&setup.data);
        let (tidies, wrong) = typing::tidies_lines(&setup.data);
        problems.extend(wrong);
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
        let mut ide = Self {
            menu_bar: AppMenuBar::new(cx),
            columns: cx.new(|_| ResizableState::default()),
            rows: cx.new(|_| ResizableState::default()),
            left_open: false,
            right_open: false,
            bottom_open: false,
            sized: [false; 3],
            panel_sizes: restored.panels,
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
            subs: Vec::new(),
            sub_filter,
            asking_subs: None,
            uses: None,
            hint: None,
            asking_hint: None,
            closing: 0,
            snippets: Rc::default(),
            filling: None,
            tidies,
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
            messages: Vec::new(),
            build_output: None,
            built: None,
            help: None,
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
            let path = state.path.clone();
            if ix == restored.front {
                front = ide.tabs.len();
            }
            match ide.restore_tab(state, text, window, cx) {
                Some(tab) => ide.tabs.push(tab),
                None => problems.push(format!("{} was not found", path.display())),
            }
        }
        if ide.tabs.is_empty() {
            let first = ide.new_tab(FIRST_PROGRAM, true, window, cx);
            ide.tabs.push(first);
        }
        ide.front = front.min(ide.tabs.len() - 1);
        ide._subscriptions = vec![
            filtered,
            cx.observe_window_activation(window, |this, window, cx| {
                if window.is_window_active() {
                    this.look_at_disks(window, cx);
                }
            }),
            cx.observe_window_bounds(window, |this, window, cx| {
                this.note_window(window);
                this.keep_soon(cx);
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
        let Some(ix) = self.tab_of_uri(params) else { return };
        let found: Vec<lsp_types::Diagnostic> = params
            .get("diagnostics")
            .cloned()
            .and_then(|d| serde_json::from_value(d).ok())
            .unwrap_or_default();
        let errors = found
            .iter()
            .filter(|d| d.severity == Some(lsp_types::DiagnosticSeverity::ERROR))
            .map(|d| format!("Line {}: {}", d.range.start.line + 1, d.message))
            .collect();
        let tab = &mut self.tabs[ix];
        tab.errors = Some(errors);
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
        self.tidy_refused = false;
        self.tidy(self.tabs[ix].id, window, cx);
        cx.notify();
    }

    /// The program that Run builds: the one the file in front belongs to, or the file itself. The error is why there
    /// is none (design D2).
    fn program_to_run(&self) -> Result<PathBuf, String> {
        let tab = self.tab();
        if let Some(program) = &tab.program {
            return Ok(program.clone());
        }
        let is_program = tab.path.extension().is_some_and(|e| e.eq_ignore_ascii_case("bas"));
        if is_program || !tab.named {
            return Ok(tab.path.clone());
        }
        Err(format!(
            "No program is known to include {}, so there is nothing to run",
            tab.name()
        ))
    }

    /// The name of the program that Run builds, when it is not the file in front.
    fn other_program(&self) -> Option<String> {
        let program = self.program_to_run().ok()?;
        (!same_path(&program, &self.tab().path)).then(|| name_of(&program))
    }

    /// F5: saves the changed files of the program that the file in front belongs to, builds it and starts it. A
    /// program never saved is built from its temporary file.
    fn run_program(&mut self, _: &RunProgram, window: &mut Window, cx: &mut Context<Self>) {
        if self.building {
            return;
        }
        let source = match self.program_to_run() {
            Ok(source) => source,
            Err(why) => {
                self.say(Status::Problem(why), cx);
                return;
            }
        };
        let of_program = |tab: &Tab| {
            let program = tab.program.as_deref().unwrap_or(&tab.path);
            same_path(&tab.path, &source) || same_path(program, &source)
        };
        let to_save: Vec<u64> = self
            .tabs
            .iter()
            .filter(|tab| of_program(tab) && (tab.changed() || !tab.named))
            .map(|tab| tab.id)
            .collect();
        if !to_save.into_iter().all(|id| self.write(id, window, cx)) {
            return;
        }
        self.built = Some(source.clone());
        let Some(compiler) = self.setup.compiler.clone() else {
            // The key still runs while the menu item and the button wait; say why nothing builds.
            self.status = no_compiler();
            cx.notify();
            return;
        };
        self.building = true;
        self.status = Status::Building;
        self.messages.clear();
        cx.notify();
        let toolchain = self.setup.toolchain.clone();
        let build = cx.background_spawn(async move { compiler::build(&compiler, toolchain.as_deref(), &source) });
        self._tasks.push(cx.spawn(async move |this, cx| {
            let built = build.await;
            let _ = this.update(cx, |this, cx| this.finish_build(built, cx));
        }));
    }

    /// Shows a build's result, and starts the program when it built.
    pub(crate) fn finish_build(&mut self, built: compiler::Built, cx: &mut Context<Self>) {
        self.building = false;
        self.messages = built.messages;
        self.build_output = Some(built.output.into());
        if !self.messages.is_empty() {
            self.show_bottom(BottomTab::Problems, cx);
        }
        self.status = match (
            &built.executable,
            self.messages.iter().find(|m| m.severity == Severity::Error),
        ) {
            (_, Some(error)) => Status::Error(status_label(error, self.is_in_front(error))),
            (Some(exe), None) => match compiler::run(exe) {
                Ok(child) => {
                    let name = exe
                        .file_name()
                        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
                    self.watch_program(child, name.clone(), cx);
                    Status::Running(name)
                }
                Err(error) => Status::Problem(format!("The program did not start: {error}")),
            },
            (None, None) => Status::Problem("The build gave no program".into()),
        };
        cx.notify();
    }

    /// Waits in the background for a started program to end, then says so in the status line.
    fn watch_program(&mut self, mut child: std::process::Child, name: String, cx: &mut Context<Self>) {
        let waited = cx.background_spawn(async move { child.wait() });
        self._tasks.push(cx.spawn(async move |this, cx| {
            let line = match waited.await {
                Ok(code) if code.success() => format!("{name} ended"),
                Ok(code) => match code.code() {
                    Some(number) => format!("{name} ended with exit code {number}"),
                    None => format!("{name} ended"),
                },
                Err(error) => format!("{name}: {error}"),
            };
            let _ = this.update(cx, |this, cx| {
                if matches!(this.status, Status::Running(_)) {
                    this.status = Status::Ended(line);
                    cx.notify();
                }
            });
        }));
    }

    /// Says in the status line that a file dialog failed.
    fn dialog_failed(&mut self, error: &str, cx: &mut Context<Self>) {
        self.status = Status::Problem(format!("The file dialog failed: {error}"));
        cx.notify();
    }

    /// F1: the reference page of the word under the cursor, beside the code.
    fn show_help(&mut self, _: &ShowHelp, _window: &mut Window, cx: &mut Context<Self>) {
        self.open_right(RightTab::Help, cx);
        let Some(document) = self.tab().document.clone() else {
            // The server names the page of a word; without it, say why there is no page rather than nothing.
            let why = match &self.setup.compiler {
                None => format!(
                    "qb64rust was not found: put it on PATH, or name it in the variable `{}`.",
                    compiler::COMPILER_VARIABLE
                ),
                Some(_) => "The language server did not start; the status line says why.".to_string(),
            };
            self.help = Some(HelpPage {
                title: "Help".into(),
                text: format!("Help finds a word's page through QB64Rust's language server. {why}").into(),
            });
            cx.notify();
            return;
        };
        let (text, offset) = {
            let state = self.tab().editor.read(cx);
            (state.text().clone(), state.cursor())
        };
        let word = text.word_at(offset);
        let answer = document.ask("qb64rust/helpPage", &text, offset);
        let reference = self.setup.reference.clone();
        self._tasks.push(cx.spawn(async move |this, cx| {
            let url = match answer.recv().await {
                Ok(Ok(value)) => value.get("url").and_then(Value::as_str).map(str::to_string),
                _ => None,
            };
            let page = match url {
                Some(url) => read_page(reference.as_deref(), &url).unwrap_or_else(|| format!("See {url}")),
                None => format!("No page of the reference is about `{word}`."),
            };
            let _ = this.update(cx, |this, cx| {
                this.help = Some(HelpPage {
                    title: word.to_uppercase().into(),
                    text: page.into(),
                });
                cx.notify();
            });
        }));
    }

    /// File, Exit: close the IDE, as the window's close button does. The language server stops when its client
    /// is dropped (`LspClient`'s `Drop`).
    fn exit(&mut self, _: &Exit, window: &mut Window, cx: &mut Context<Self>) {
        if self.may_close(cx) {
            window.remove_window();
            cx.quit();
        }
    }

    /// Help, About: the IDE's version and the compiler it uses, beside the code.
    fn about(&mut self, _: &About, _window: &mut Window, cx: &mut Context<Self>) {
        let compiler = match &self.setup.compiler {
            Some(path) => format!("The compiler is `{}`.", path.display()),
            None => format!(
                "No compiler was found: put `qb64rust` on PATH, or name it in the variable `{}`.",
                compiler::COMPILER_VARIABLE
            ),
        };
        self.help = Some(HelpPage {
            title: "About".into(),
            text: format!("# QB64Rust IDE\n\nVersion {}.\n\n{compiler}", env!("CARGO_PKG_VERSION")).into(),
        });
        self.open_right(RightTab::Help, cx);
        cx.notify();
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
            recent: self.recent_files.clone(),
            can_reopen: !self.closed.is_empty(),
            can_read_again: self.can_read_again(),
            encoding: self.tab().format.encoding,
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

    /// The program of the last build, for the window's tests.
    #[cfg(test)]
    pub(crate) fn built(&self) -> Option<&Path> {
        self.built.as_deref()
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

/// The page of the reference that `url` names, read from the folder of pages, without the source comments
/// that the reference keeps under each rule.
fn read_page(reference: Option<&Path>, url: &str) -> Option<String> {
    let name = url.trim_end_matches('/').rsplit('/').next()?;
    let text = std::fs::read_to_string(reference?.join(format!("{name}.md"))).ok()?;
    Some(
        text.lines()
            .filter(|line| !line.trim_start().starts_with("<!--"))
            .collect::<Vec<_>>()
            .join("\n"),
    )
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
    use super::{read_page, short_name, status_label};
    use crate::compiler::{Message, Severity};

    #[test]
    fn a_page_is_read_without_its_source_comments() {
        let folder = std::env::temp_dir().join(format!("qb64rust-ide-test-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("print.md"), "# PRINT\n<!-- src: x -->\nWrites text.\n").unwrap();
        let page = read_page(Some(&folder), "https://example.org/docs/reference/print/");
        let _ = std::fs::remove_dir_all(&folder);
        assert_eq!(page.as_deref(), Some("# PRINT\nWrites text."));
    }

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
