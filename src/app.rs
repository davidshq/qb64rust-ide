//! The window: the editor, a toolbar, help beside the code, the list of problems and one status line.

use std::path::{Path, PathBuf};
use std::rc::Rc;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::highlighter::Diagnostic;
use gpui_kit::component::input::{Editor, EditorState, InputEvent, Position, RopeExt, TabSize};
use gpui_kit::component::label::Label;
use gpui_kit::component::resizable::{h_resizable, resizable_panel};
use gpui_kit::component::text::TextView;
use gpui_kit::component::{ActiveTheme, Disableable as _, Sizable, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use serde_json::Value;

use crate::compiler::{self, Message, Severity};
use crate::lsp_client::{LspClient, file_uri};
use crate::providers::{Document, LocalColors, ServerProviders};

actions!(ide, [RunProgram, ShowHelp, SaveProgram, OpenProgram, NewProgram]);

/// The keys of the window's commands: F5 runs and F1 helps, as in QBasic and QB64's own IDE.
pub fn bind_keys(cx: &mut App) {
    let mac = cfg!(target_os = "macos");
    cx.bind_keys([
        KeyBinding::new("f5", RunProgram, None),
        KeyBinding::new("f1", ShowHelp, None),
        KeyBinding::new(if mac { "cmd-s" } else { "ctrl-s" }, SaveProgram, None),
        KeyBinding::new(if mac { "cmd-o" } else { "ctrl-o" }, OpenProgram, None),
        KeyBinding::new(if mac { "cmd-n" } else { "ctrl-n" }, NewProgram, None),
    ]);
}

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

/// The whole window.
pub struct Ide {
    editor: Entity<EditorState>,
    document: Option<Rc<Document>>,
    /// The file the program is in. A new program lives in a file of its own in the temporary folder until it is
    /// saved, so that the compiler and the server have a file to read.
    path: PathBuf,
    /// Whether `path` is a place the user chose.
    named: bool,
    compiler: Option<PathBuf>,
    reference: Option<PathBuf>,
    status: Status,
    /// The last build's messages.
    messages: Vec<Message>,
    /// The server's errors as you type, for the status line.
    live_errors: Vec<String>,
    help: Option<HelpPage>,
    _subscriptions: Vec<Subscription>,
    _tasks: Vec<Task<()>>,
}

impl Ide {
    /// The window's view, with the server started when the compiler is found.
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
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
        let compiler = compiler::find_compiler();
        let reference = compiler::find_reference();
        let path = untitled_path();
        let mut ide = Self {
            editor: editor.clone(),
            document: None,
            path,
            named: false,
            compiler,
            reference,
            status: Status::Ready,
            messages: Vec::new(),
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
        if ide.compiler.is_none() {
            ide.status = Status::Problem(format!(
                "qb64rust was not found: put it on PATH, or name it in the variable {}",
                compiler::COMPILER_VARIABLE
            ));
        }
        ide
    }

    /// Starts `qb64rust lsp`, connects the editor to it and listens for its diagnostics.
    fn start_server(&mut self, cx: &mut Context<Self>) {
        let Some(compiler) = &self.compiler else { return };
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
        match std::fs::write(&self.path, text.as_bytes()) {
            Ok(()) => {
                if let Some(document) = &self.document {
                    document.sync(&text);
                    document.saved();
                }
                true
            }
            Err(error) => {
                self.status = Status::Problem(format!("{} could not be saved: {error}", self.path.display()));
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
        let Some(compiler) = self.compiler.clone() else { return };
        self.status = Status::Building;
        self.messages.clear();
        cx.notify();
        let source = self.path.clone();
        let build = cx.background_spawn(async move { compiler::build(&compiler, &source) });
        self._tasks.push(cx.spawn(async move |this, cx| {
            let built = build.await;
            let _ = this.update(cx, |this, cx| this.finish_build(built, cx));
        }));
    }

    /// Shows a build's result, and starts the program when it built.
    fn finish_build(&mut self, built: compiler::Built, cx: &mut Context<Self>) {
        self.messages = built.messages;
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
        let start = dirs_documents();
        let chosen = cx.prompt_for_new_path(&start, Some("program.bas"));
        self._tasks.push(cx.spawn(async move |this, cx| {
            let path = match chosen.await {
                Ok(Ok(Some(path))) => path,
                Ok(Ok(None)) => return,
                failed => {
                    let error = dialog_error(failed.map(|r| r.map(|_| ())));
                    let _ = this.update(cx, |this, cx| this.dialog_failed(&error, cx));
                    return;
                }
            };
            let _ = this.update(cx, |this, cx| {
                this.path = path;
                this.named = true;
                if this.write_file(cx)
                    && let Some(document) = &this.document
                {
                    document.open(file_uri(&this.path), &this.editor.read(cx).value());
                }
                cx.notify();
            });
        }));
    }

    /// Ctrl+O: open a program.
    fn open_program(&mut self, _: &OpenProgram, window: &mut Window, cx: &mut Context<Self>) {
        let chosen = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Open a program".into()),
        });
        self._tasks.push(cx.spawn_in(window, async move |this, cx| {
            let paths = match chosen.await {
                Ok(Ok(Some(paths))) => paths,
                Ok(Ok(None)) => return,
                failed => {
                    let error = dialog_error(failed.map(|r| r.map(|_| ())));
                    let _ = this.update(cx, |this, cx| this.dialog_failed(&error, cx));
                    return;
                }
            };
            let Some(path) = paths.into_iter().next() else { return };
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
        self.path = untitled_path();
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
        let Some(document) = self.document.clone() else { return };
        let (text, offset) = {
            let state = self.editor.read(cx);
            (state.text().clone(), state.cursor())
        };
        let word = text.word_at(offset);
        let answer = document.ask("qb64rust/helpPage", &text, offset);
        let reference = self.reference.clone();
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

    /// The toolbar: the program's name, then the commands.
    fn render_toolbar(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let building = self.status == Status::Building;
        h_flex()
            .gap_2()
            .px_3()
            .py_2()
            .border_b_1()
            .border_color(cx.theme().border)
            .child(
                Button::new("run")
                    .primary()
                    .label("Run  F5")
                    .loading(building)
                    .disabled(building || self.compiler.is_none())
                    .on_click(cx.listener(|this, _, window, cx| this.run_program(&RunProgram, window, cx))),
            )
            .child(
                Button::new("new")
                    .ghost()
                    .label("New")
                    .on_click(cx.listener(|this, _, window, cx| this.new_program(&NewProgram, window, cx))),
            )
            .child(
                Button::new("open")
                    .ghost()
                    .label("Open")
                    .on_click(cx.listener(|this, _, window, cx| this.open_program(&OpenProgram, window, cx))),
            )
            .child(
                Button::new("save")
                    .ghost()
                    .label("Save")
                    .on_click(cx.listener(|this, _, window, cx| this.save_program(&SaveProgram, window, cx))),
            )
            .child(
                Button::new("help")
                    .ghost()
                    .label("Help  F1")
                    .on_click(cx.listener(|this, _, window, cx| this.show_help(&ShowHelp, window, cx))),
            )
            .child(div().flex_1())
            .child(Label::new(self.program_name()).text_color(cx.theme().muted_foreground))
    }

    /// The help pane, when a page is open.
    fn render_help(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let help = self.help.as_ref()?;
        Some(
            v_flex()
                .size_full()
                .border_l_1()
                .border_color(cx.theme().border)
                .child(
                    h_flex()
                        .px_3()
                        .py_1()
                        .child(Label::new(help.title.clone()))
                        .child(div().flex_1())
                        .child(
                            Button::new("close-help")
                                .ghost()
                                .xsmall()
                                .label("Close")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.help = None;
                                    cx.notify();
                                })),
                        ),
                )
                .child(
                    div()
                        .id("help-page")
                        .flex_1()
                        .overflow_y_scroll()
                        .px_3()
                        .child(TextView::markdown("help-text", help.text.clone())),
                ),
        )
    }

    /// The last build's messages, each a button that goes to its line.
    fn render_problems(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        if self.messages.is_empty() {
            return None;
        }
        let rows = self.messages.iter().enumerate().map(|(ix, message)| {
            let label = message_label(message, &self.path);
            let message = message.clone();
            Button::new(("problem", ix))
                .ghost()
                .small()
                .label(label)
                .when(message.severity == Severity::Error, |b| b.text_color(cx.theme().danger))
                .on_click(cx.listener(move |this, _, window, cx| this.go_to(&message, window, cx)))
        });
        Some(
            v_flex()
                .id("problems")
                .max_h(px(160.))
                .overflow_y_scroll()
                .border_t_1()
                .border_color(cx.theme().border)
                .px_2()
                .py_1()
                .children(rows),
        )
    }

    /// The one status line: "OK", the first error, or what is happening.
    fn render_status(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let (text, color) = match &self.status {
            Status::Ready => (String::new(), cx.theme().muted_foreground),
            Status::Ok => ("OK".to_string(), cx.theme().success),
            Status::Building => ("Building…".to_string(), cx.theme().muted_foreground),
            Status::Running(name) => (format!("Running {name}"), cx.theme().success),
            Status::Ended(line) => (line.clone(), cx.theme().muted_foreground),
            Status::Error(line) => (line.clone(), cx.theme().danger),
            Status::Problem(line) => (line.clone(), cx.theme().danger),
        };
        h_flex()
            .px_3()
            .py_1()
            .border_t_1()
            .border_color(cx.theme().border)
            .child(Label::new(text).text_color(color))
    }
}

impl Render for Ide {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        window.set_window_title(&format!("{} - QB64Rust", self.program_name()));
        let editor = Editor::new(&self.editor)
            .bordered(false)
            .h_full()
            .font_family(cx.theme().mono_font_family.clone())
            .text_size(cx.theme().mono_font_size);
        let help = self.render_help(cx);
        v_flex()
            .id("ide")
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .on_action(cx.listener(Self::run_program))
            .on_action(cx.listener(Self::show_help))
            .on_action(cx.listener(Self::save_program))
            .on_action(cx.listener(Self::open_program))
            .on_action(cx.listener(Self::new_program))
            .child(self.render_toolbar(cx))
            .child(
                div().flex_1().min_h_0().child(
                    h_resizable("code-and-help")
                        .child(resizable_panel().child(editor))
                        .when_some(help, |group, help| {
                            group.child(resizable_panel().size(px(420.)).child(help))
                        }),
                ),
            )
            .children(self.render_problems(cx))
            .child(self.render_status(cx))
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

/// The text of a file dialog's failure: the dialog's own error, or the channel's when the dialog went away.
fn dialog_error<C: std::fmt::Display>(failed: Result<anyhow::Result<()>, C>) -> String {
    match failed {
        Ok(Err(error)) => error.to_string(),
        Err(canceled) => canceled.to_string(),
        Ok(Ok(())) => String::new(),
    }
}

/// A file of its own in the temporary folder, for a program not saved yet.
fn untitled_path() -> PathBuf {
    let folder = std::env::temp_dir()
        .join("qb64rust-ide")
        .join(format!("untitled-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&folder);
    let mut n = 1;
    loop {
        let path = folder.join(format!("untitled{n}.bas"));
        if !path.exists() {
            return path;
        }
        n += 1;
    }
}

/// Where a first save is offered: the user's Documents folder, else the home folder, else the current one. The
/// system is asked where Documents is (on Windows its known folder), because it may be moved, as OneDrive does.
fn dirs_documents() -> PathBuf {
    dirs::document_dir()
        .filter(|folder| folder.is_dir())
        .or_else(dirs::home_dir)
        .unwrap_or_else(|| PathBuf::from("."))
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
