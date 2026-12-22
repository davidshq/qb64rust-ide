//! The window's state and its commands: the program, the editor, the server, builds, files and help. How it is
//! drawn is in `layout.rs`.

use std::path::{Path, PathBuf};
use std::rc::Rc;

use gpui_kit::component::highlighter::Diagnostic;
use gpui_kit::component::input::{EditorState, InputEvent, Position, RopeExt, TabSize};
use gpui_kit::component::menu::AppMenuBar;
use gpui_kit::component::resizable::ResizableState;
use gpui_kit::*;
use serde_json::Value;

use crate::compiler::{self, Message, Severity};
use crate::lsp_client::{LspClient, file_uri};
use crate::menus::{
    About, Exit, NewProgram, OpenProgram, RunProgram, SaveProgram, SaveProgramAs, ShowHelp, ShowOutput, ShowProblems,
};
use crate::providers::{Document, LocalColors, ServerProviders};
use crate::setup::Setup;

// A child module, so that the drawing reads the window's state without making it public.
#[path = "layout.rs"]
mod layout;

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
    /// Moving around the program. Nothing opens it yet.
    Left,
    /// What is read beside the code: Help.
    Right,
    /// Lists and the program's output: Problems and Output.
    Bottom,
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
    bottom_open: bool,
    /// The panels that have been given their first size: left, right, bottom. The library opens a panel that was
    /// hidden from the start at its smallest size, so the window sets its size once, the first time it opens.
    sized: [bool; 3],
    bottom_tab: BottomTab,
    /// Where the keys go while a panel has them, so that Esc can close it.
    left_focus: FocusHandle,
    right_focus: FocusHandle,
    bottom_focus: FocusHandle,
    editor: Entity<EditorState>,
    document: Option<Rc<Document>>,
    /// The file the program is in. A new program lives in a file of its own in the temporary folder until it is
    /// saved, so that the compiler and the server have a file to read.
    path: PathBuf,
    /// Whether `path` is a place the user chose.
    named: bool,
    setup: Setup,
    status: Status,
    /// The last build's messages.
    messages: Vec<Message>,
    /// Everything the last build printed; `None` before the first build.
    build_output: Option<SharedString>,
    /// The server's errors as you type, for the status line.
    live_errors: Vec<String>,
    help: Option<HelpPage>,
    _subscriptions: Vec<Subscription>,
    _tasks: Vec<Task<()>>,
}

impl Ide {
    /// The window's view, with the server started when the compiler is found.
    pub fn new(setup: Setup, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let editor = cx.new(|cx| {
            EditorState::new(window, cx)
                .language(crate::highlight::LANGUAGE)
                .line_number(true)
                .folding(true)
                .tab_size(TabSize {
                    tab_size: 4,
                    hard_tabs: false,
                })
                .soft_wrap(false)
                .default_value(FIRST_PROGRAM)
        });
        let path = setup.untitled_path();
        crate::menus::set_menus(setup.compiler.is_some(), cx);
        let mut ide = Self {
            menu_bar: AppMenuBar::new(cx),
            columns: cx.new(|_| ResizableState::default()),
            rows: cx.new(|_| ResizableState::default()),
            left_open: false,
            bottom_open: false,
            sized: [false; 3],
            bottom_tab: BottomTab::Problems,
            left_focus: cx.focus_handle(),
            right_focus: cx.focus_handle(),
            bottom_focus: cx.focus_handle(),
            editor: editor.clone(),
            document: None,
            path,
            named: false,
            setup,
            status: Status::Ready,
            messages: Vec::new(),
            build_output: None,
            live_errors: Vec::new(),
            help: None,
            _subscriptions: Vec::new(),
            _tasks: Vec::new(),
        };
        let _ = std::fs::write(&ide.path, FIRST_PROGRAM);
        ide.start_server(cx);
        ide._subscriptions
            .push(cx.subscribe(&editor, |this, editor, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change)
                    && let Some(document) = &this.document
                {
                    document.sync(&editor.read(cx).value());
                }
            }));
        let focus = editor.focus_handle(cx);
        window.defer(cx, move |window, cx| focus.focus(window, cx));
        if ide.setup.compiler.is_none() {
            ide.status = no_compiler();
        }
        ide
    }

    /// Starts `qb64rust lsp`, connects the editor to it and listens for its diagnostics.
    fn start_server(&mut self, cx: &mut Context<Self>) {
        let Some(compiler) = &self.setup.compiler else { return };
        let folder = self.path.parent().map_or_else(|| PathBuf::from("."), Path::to_path_buf);
        let client = match LspClient::start(compiler, &folder) {
            Ok(client) => client,
            Err(error) => {
                self.status = Status::Problem(format!("The language server did not start: {error}"));
                return;
            }
        };
        let document = Document::new(client.clone());
        document.open(file_uri(&self.path), &self.editor.read(cx).value());
        self.editor.update(cx, |state, cx| {
            let providers = Rc::new(ServerProviders(document.clone()));
            let lsp = state.lsp_mut();
            lsp.completion_provider = Some(providers.clone());
            lsp.hover_provider = Some(providers.clone());
            lsp.definition_provider = Some(providers);
            lsp.semantic_tokens_provider = Some(Rc::new(LocalColors));
            cx.notify();
        });
        self.document = Some(document);
        let notifications = client.notifications.clone();
        self._tasks.push(cx.spawn(async move |this, cx| {
            while let Ok((method, params)) = notifications.recv().await {
                if method != "textDocument/publishDiagnostics" {
                    continue;
                }
                if this.update(cx, |this, cx| this.show_diagnostics(&params, cx)).is_err() {
                    break;
                }
            }
        }));
    }

    /// Puts the server's diagnostics of the open document under the code and in the status line.
    fn show_diagnostics(&mut self, params: &Value, cx: &mut Context<Self>) {
        let Some(document) = &self.document else { return };
        if params.get("uri").and_then(Value::as_str) != Some(document.uri().as_str()) {
            return;
        }
        let found: Vec<lsp_types::Diagnostic> = params
            .get("diagnostics")
            .cloned()
            .and_then(|d| serde_json::from_value(d).ok())
            .unwrap_or_default();
        self.live_errors = found
            .iter()
            .filter(|d| d.severity == Some(lsp_types::DiagnosticSeverity::ERROR))
            .map(|d| format!("Line {}: {}", d.range.start.line + 1, d.message))
            .collect();
        self.editor.update(cx, |state, cx| {
            if let Some(set) = state.diagnostics_mut() {
                set.clear();
                set.extend(found.into_iter().map(Diagnostic::from));
            }
            cx.notify();
        });
        if matches!(
            self.status,
            Status::Ready | Status::Ok | Status::Ended(_) | Status::Error(_)
        ) {
            self.status = match self.live_errors.first() {
                Some(first) => Status::Error(first.clone()),
                None => Status::Ok,
            };
        }
        cx.notify();
    }

    /// Writes the editor's text to the program's file.
    fn write_file(&mut self, cx: &mut Context<Self>) -> bool {
        let text = self.editor.read(cx).value();
        let path = self.path.clone();
        if !self.write_text_to(&path, &text, cx) {
            return false;
        }
        if let Some(document) = &self.document {
            document.sync(&text);
            document.saved();
        }
        true
    }

    /// Writes `text` to `path`, or says in the status line why it could not.
    fn write_text_to(&mut self, path: &Path, text: &str, cx: &mut Context<Self>) -> bool {
        match std::fs::write(path, text.as_bytes()) {
            Ok(()) => true,
            Err(error) => {
                self.status = Status::Problem(format!("{} could not be saved: {error}", path.display()));
                cx.notify();
                false
            }
        }
    }

    /// F5: save the program, build it and start it. A program never saved is built from its temporary file.
    fn run_program(&mut self, _: &RunProgram, _window: &mut Window, cx: &mut Context<Self>) {
        if self.status == Status::Building || !self.write_file(cx) {
            return;
        }
        let Some(compiler) = self.setup.compiler.clone() else {
            // The key still runs while the menu item and the button wait; say why nothing builds.
            self.status = no_compiler();
            cx.notify();
            return;
        };
        self.status = Status::Building;
        self.messages.clear();
        cx.notify();
        let source = self.path.clone();
        let toolchain = self.setup.toolchain.clone();
        let build = cx.background_spawn(async move { compiler::build(&compiler, toolchain.as_deref(), &source) });
        self._tasks.push(cx.spawn(async move |this, cx| {
            let built = build.await;
            let _ = this.update(cx, |this, cx| this.finish_build(built, cx));
        }));
    }

    /// Shows a build's result, and starts the program when it built.
    pub(crate) fn finish_build(&mut self, built: compiler::Built, cx: &mut Context<Self>) {
        self.messages = built.messages;
        self.build_output = Some(built.output.into());
        if !self.messages.is_empty() {
            self.show_bottom(BottomTab::Problems, cx);
        }
        self.status = match (
            &built.executable,
            self.messages.iter().find(|m| m.severity == Severity::Error),
        ) {
            (_, Some(error)) => Status::Error(status_label(error, &self.path)),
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

    /// Ctrl+S: save, asking for a place the first time.
    fn save_program(&mut self, _: &SaveProgram, _window: &mut Window, cx: &mut Context<Self>) {
        if self.named {
            self.write_file(cx);
            return;
        }
        self.save_to_chosen_path(cx);
    }

    /// File, Save As: ask where, always, starting in the program's folder or, for a program never saved, in
    /// Documents. The old file is left as it was.
    fn save_program_as(&mut self, _: &SaveProgramAs, _window: &mut Window, cx: &mut Context<Self>) {
        self.save_to_chosen_path(cx);
    }

    /// Asks where to save the program, then writes it there and makes that file the program.
    fn save_to_chosen_path(&mut self, cx: &mut Context<Self>) {
        let (folder, name) = match (self.named, self.path.parent(), self.path.file_name()) {
            (true, Some(folder), Some(name)) => (folder.to_path_buf(), name.to_string_lossy().into_owned()),
            _ => (self.setup.documents.clone(), "program.bas".to_string()),
        };
        let chosen = self.setup.dialogs.save_path(&folder, &name, cx);
        self._tasks.push(cx.spawn(async move |this, cx| {
            let path = match chosen.await {
                Ok(Some(path)) => path,
                Ok(None) => return,
                Err(error) => {
                    let _ = this.update(cx, |this, cx| this.dialog_failed(&error, cx));
                    return;
                }
            };
            let _ = this.update(cx, |this, cx| {
                // The new file becomes the program only once it is written; a failed write leaves the program
                // where it was.
                let text = this.editor.read(cx).value();
                if !this.write_text_to(&path, &text, cx) {
                    return;
                }
                this.path = path;
                this.named = true;
                if let Some(document) = &this.document {
                    document.open(file_uri(&this.path), &text);
                    document.saved();
                }
                cx.notify();
            });
        }));
    }

    /// Ctrl+O: open a program.
    fn open_program(&mut self, _: &OpenProgram, window: &mut Window, cx: &mut Context<Self>) {
        let chosen = self.setup.dialogs.open_path(cx);
        self._tasks.push(cx.spawn_in(window, async move |this, cx| {
            let path = match chosen.await {
                Ok(Some(path)) => path,
                Ok(None) => return,
                Err(error) => {
                    let _ = this.update(cx, |this, cx| this.dialog_failed(&error, cx));
                    return;
                }
            };
            let _ = this.update_in(cx, |this, window, cx| this.load(path, window, cx));
        }));
    }

    /// Says in the status line that a file dialog failed.
    fn dialog_failed(&mut self, error: &str, cx: &mut Context<Self>) {
        self.status = Status::Problem(format!("The file dialog failed: {error}"));
        cx.notify();
    }

    /// Shows the program in `path` in the editor.
    fn load(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        // A file in code page 437 is not UTF-8; its bytes above 127 are shown as replacement characters here.
        let text = match std::fs::read(&path) {
            Ok(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
            Err(error) => {
                self.status = Status::Problem(format!("{} could not be read: {error}", path.display()));
                cx.notify();
                return;
            }
        };
        self.path = path;
        self.named = true;
        self.set_text(&text, window, cx);
    }

    /// Ctrl+N: a new, empty program.
    fn new_program(&mut self, _: &NewProgram, window: &mut Window, cx: &mut Context<Self>) {
        self.path = self.setup.untitled_path();
        self.named = false;
        let _ = std::fs::write(&self.path, "");
        self.set_text("", window, cx);
    }

    /// Replaces the editor's text and tells the server about the new document.
    fn set_text(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let text_owned = text.to_string();
        self.editor
            .update(cx, |state, cx| state.set_value(text_owned, window, cx));
        if let Some(document) = &self.document {
            document.open(file_uri(&self.path), text);
        }
        self.messages.clear();
        self.status = Status::Ready;
        cx.notify();
    }

    /// F1: the reference page of the word under the cursor, beside the code.
    fn show_help(&mut self, _: &ShowHelp, _window: &mut Window, cx: &mut Context<Self>) {
        let Some(document) = self.document.clone() else {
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
            let state = self.editor.read(cx);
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
        window.remove_window();
        cx.quit();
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
        cx.notify();
    }

    /// Whether a panel is open. The right panel is open while it has a page to show.
    pub fn is_open(&self, panel: Panel) -> bool {
        match panel {
            Panel::Left => self.left_open,
            Panel::Right => self.help.is_some(),
            Panel::Bottom => self.bottom_open,
        }
    }

    /// Closes a panel, and gives the keys back to the code, its cursor where it was. Nothing else changes.
    fn close_panel(&mut self, panel: Panel, window: &mut Window, cx: &mut Context<Self>) {
        match panel {
            Panel::Left => self.left_open = false,
            Panel::Right => self.help = None,
            Panel::Bottom => self.bottom_open = false,
        }
        let focus = self.editor.focus_handle(cx);
        focus.focus(window, cx);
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

    /// Moves the cursor to a message's line.
    fn go_to(&mut self, message: &Message, window: &mut Window, cx: &mut Context<Self>) {
        // A line of another file, such as a C++ header, is not a line of the program in the editor.
        if !about_program(message, &self.path) {
            return;
        }
        let position = Position::new(message.line.saturating_sub(1), message.column.saturating_sub(1));
        self.editor.update(cx, |state, cx| {
            state.set_cursor_position(position, window, cx);
            state.focus(window, cx);
        });
    }

    /// The editor, for the window's tests.
    #[cfg(test)]
    pub(crate) fn editor(&self) -> &Entity<EditorState> {
        &self.editor
    }

    /// The program's file, for the window's tests.
    #[cfg(test)]
    pub(crate) fn path(&self) -> &Path {
        &self.path
    }

    /// The program's name for the title and the toolbar.
    fn program_name(&self) -> String {
        if self.named {
            self.path
                .file_name()
                .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
        } else {
            "Untitled".into()
        }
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

/// Whether a message is about the program itself, whose file is `program`, rather than about another file, such
/// as a C++ header of a `DECLARE LIBRARY`. A message that names no file is about the program.
fn about_program(message: &Message, program: &Path) -> bool {
    message.file.is_empty()
        || program
            .file_name()
            .is_some_and(|name| name.eq_ignore_ascii_case(short_name(&message.file)))
}

/// A message's first line with its place: "line 4: …" in the program, "bad.h, line 1: …" in another file.
fn message_label(message: &Message, program: &Path) -> String {
    let first = message.text.lines().next().unwrap_or("");
    if about_program(message, program) {
        format!("line {}: {first}", message.line)
    } else {
        format!("{}, line {}: {first}", short_name(&message.file), message.line)
    }
}

/// [`message_label`] for the status line, where it starts a sentence: "Line 4: …".
fn status_label(message: &Message, program: &Path) -> String {
    let label = message_label(message, program);
    match label.strip_prefix("line ") {
        Some(rest) => format!("Line {rest}"),
        None => label,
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
    use std::path::Path;

    #[test]
    fn a_page_is_read_without_its_source_comments() {
        let folder = std::env::temp_dir().join(format!("qb64rust-ide-test-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("print.md"), "# PRINT\n<!-- src: x -->\nWrites text.\n").unwrap();
        let page = read_page(Some(&folder), "https://example.org/docs/reference/print/");
        let _ = std::fs::remove_dir_all(&folder);
        assert_eq!(page.as_deref(), Some("# PRINT\nWrites text."));
    }

    /// A message of the program gives its line alone; one of a C++ header names the header, so that its line is
    /// not taken for a line of the program.
    #[test]
    fn a_message_of_another_file_names_it() {
        let message = |file: &str, line| Message {
            file: file.into(),
            line,
            column: 1,
            severity: Severity::Error,
            text: "expected expression\nmore".into(),
        };
        let program = Path::new("C:\\temp\\untitled1.bas");
        assert_eq!(
            status_label(&message("untitled1.bas", 4), program),
            "Line 4: expected expression"
        );
        assert_eq!(status_label(&message("", 1), program), "Line 1: expected expression");
        assert_eq!(
            status_label(&message("C:/libs/bad.h", 1), program),
            "bad.h, line 1: expected expression"
        );
    }

    #[test]
    fn a_name_loses_its_folder() {
        assert_eq!(short_name("C:\\games\\lib.bm"), "lib.bm");
        assert_eq!(short_name("lib/turn.bm"), "turn.bm");
        assert_eq!(short_name("a.bas"), "a.bas");
    }
}
