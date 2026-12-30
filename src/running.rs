//! Building, checking and running a program: its command line, its console in the Output tab, and how it is ended (the
//! OpenSpec change `run-commands`). Starting a process and reading its pipes is in `program.rs`.

use std::path::{Path, PathBuf};
use std::time::Duration;

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::*;

use super::debugging::{First, Session};
use super::tabs::Tab;
use super::{BottomTab, Ide, Status, no_compiler, status_label};
use crate::compiler::{self, Severity};
use crate::files::{Encoding, is_basic, name_of, same_path};
use crate::folder::contains;
use crate::menus::{
    BuildProgram, CheckProgram, CloseArguments, OwnConsole, RunPlain, RunProgram, SetArguments, StopProgram,
};
use crate::program::{ConsoleText, Kind, Program, kind_of, typed_line};
use crate::run_options::Options;

/// How often a program with its console in the Output tab is looked at,
const CONSOLE_LOOK: Duration = Duration::from_millis(50);
/// and one with a window of its own, which can only end.
const WINDOW_LOOK: Duration = Duration::from_millis(200);

/// How many looks without new text end a program that is gone while its pipe is open still. A program that it started
/// and that goes on holds the pipe.
const QUIET_LOOKS: u32 = 5;

/// What a build is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Goal {
    /// Build the program and start it.
    Run,
    /// Build it for the debugger, and start it with that.
    Debug(First),
    /// Build it only.
    Build,
    /// Look for errors without building.
    Check,
}

/// A program that was started and runs still.
pub struct Running {
    /// Its number.
    pub id: u64,
    /// The name of its executable.
    pub name: String,
    /// Its main file.
    pub source: PathBuf,
    pub exe: PathBuf,
    /// What it gets as its command line.
    pub arguments: String,
    /// Whether its console is the Output tab.
    pub piped: bool,
    /// The program; `None` until the debugger has started it. With the debugger it is the command that became the
    /// program.
    program: Option<Program>,
    /// The session with the debugger, for a program that runs with it.
    pub debug: Option<Box<Session>>,
    /// The encoding of its strings, for what is typed.
    encoding: Encoding,
    /// What was typed before the debugger had started it.
    typed: Vec<Vec<u8>>,
    /// The looks without new text since it ended.
    quiet: u32,
}

impl Running {
    /// The program is there now, and gets what was typed for it.
    pub fn started(&mut self, program: Program) {
        for line in std::mem::take(&mut self.typed) {
            program.send(line);
        }
        self.program = Some(program);
    }

    /// Ends it now, and waits until it is gone, so that its executable can be written again.
    pub fn stop(&mut self) {
        if let Some(session) = &self.debug {
            session.end();
        }
        if let Some(program) = &mut self.program {
            program.stop();
        }
    }

    /// How it ended, with its exit code when it has one, or `None` while it runs.
    fn ended(&mut self) -> Option<std::io::Result<Option<i32>>> {
        if let Some(session) = &self.debug {
            return session.ended.map(Ok);
        }
        let ended = self.program.as_mut()?.ended()?;
        Some(ended.map(|status| status.code()))
    }

    /// What it has printed since the last time, and whether more can come.
    fn read(&self) -> (Vec<u8>, bool) {
        self.program.as_ref().map_or_else(Default::default, Program::read)
    }
}

/// The question for a program's command line, above the code.
pub struct ArgumentsQuestion {
    /// The box it is typed in.
    pub input: Entity<InputState>,
    /// The program's name.
    pub name: String,
    /// The program, and whether the user chose that path.
    of: (PathBuf, bool),
    _enter: Subscription,
}

impl Ide {
    /// The program that Run builds: the one the file in front belongs to, or the file itself. The error is why there
    /// is none (design D2 of `files-and-session`).
    pub(super) fn program_to_run(&self) -> Result<PathBuf, String> {
        let tab = self.tab();
        if !tab.is_basic() {
            return Err(format!("{} is not a program", tab.name()));
        }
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

    /// The name of a program: its tab's when it is open, since that of an unsaved one is not its file's.
    fn name_of_program(&self, path: &Path) -> String {
        self.tab_of(path)
            .map_or_else(|| name_of(path), |ix| self.tabs[ix].name())
    }

    /// Whether the user chose the path of a program. One that is not open is on disk, so it has a name.
    pub(super) fn is_named(&self, path: &Path) -> bool {
        self.tab_of(path).is_none_or(|ix| self.tabs[ix].named)
    }

    /// The options of the program that Run builds.
    pub(super) fn options_to_run(&self) -> Options {
        let program = self.program_to_run().ok();
        program.map_or_else(Options::default, |path| {
            self.run_options.get(&path, self.is_named(&path))
        })
    }

    /// What the toolbar says that Run runs: the program's name when it is not the file in front, and its command line.
    pub(super) fn run_target(&self) -> Option<String> {
        let program = self.program_to_run().ok()?;
        let arguments = self.options_to_run().arguments;
        let other = !same_path(&program, &self.tab().path);
        let name = self.name_of_program(&program);
        match (other, arguments.is_empty()) {
            (false, true) => None,
            (true, true) => Some(name),
            (_, false) => Some(format!("{name} {arguments}")),
        }
    }

    /// The name of the program that Run builds, and its command line.
    pub(super) fn program_and_arguments(&self) -> Option<String> {
        let program = self.program_to_run().ok()?;
        let line = format!("{} {}", self.name_of_program(&program), self.options_to_run().arguments);
        Some(line.trim_end().to_string())
    }

    /// F5: builds the program that the file in front belongs to, and starts it with the debugger. One that is stopped
    /// goes on instead.
    pub(super) fn run_program(&mut self, _: &RunProgram, window: &mut Window, cx: &mut Context<Self>) {
        if self.shows_stop() {
            self.continue_program(window, cx);
        } else {
            self.start_build(Goal::Debug(First::Breakpoint), window, cx);
        }
    }

    /// Ctrl+F5: builds the program and starts it without the debugger.
    pub(super) fn run_plain(&mut self, _: &RunPlain, window: &mut Window, cx: &mut Context<Self>) {
        self.start_build(Goal::Run, window, cx);
    }

    /// Run, Build Only.
    pub(super) fn build_program(&mut self, _: &BuildProgram, window: &mut Window, cx: &mut Context<Self>) {
        self.start_build(Goal::Build, window, cx);
    }

    /// Run, Check Without Building: the errors, and the warnings about likely mistakes.
    pub(super) fn check_program(&mut self, _: &CheckProgram, window: &mut Window, cx: &mut Context<Self>) {
        self.start_build(Goal::Check, window, cx);
    }

    /// Saves the changed files of the program that the file in front belongs to, then builds or checks it. A program
    /// never saved is built from its temporary file.
    pub(super) fn start_build(&mut self, goal: Goal, window: &mut Window, cx: &mut Context<Self>) {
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
        // The server tells of BASIC files only which program they belong to, and a program can include any file. One
        // that the user did not change is left alone: the program may write it, or the user may have deleted it.
        let may_be_included = |tab: &Tab| {
            let folder = source.parent();
            tab.named && !is_basic(&tab.path) && folder.is_some_and(|folder| contains(folder, &tab.path))
        };
        let to_save: Vec<u64> = self
            .tabs
            .iter()
            .filter(|tab| of_program(tab) && (tab.changed() || !tab.named) || may_be_included(tab) && tab.edited())
            .map(|tab| tab.id)
            .collect();
        if !to_save.into_iter().all(|id| self.write(id, window, cx)) {
            return;
        }
        self.build_source(goal, source, window, cx);
    }

    /// Builds or checks the program `source`, whose files are saved.
    pub(super) fn build_source(&mut self, goal: Goal, source: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        self.built = Some(source.clone());
        let Some(compiler) = self.setup.compiler.clone() else {
            // The key still runs while the menu item and the button wait; say why nothing builds.
            self.say(no_compiler(), cx);
            return;
        };
        if goal != Goal::Check {
            // Windows does not let the compiler write over a program that runs.
            let executable = compiler::executable_for(&source);
            self.stop_where(|running| same_path(&running.exe, &executable), window, cx);
        }
        if matches!(goal, Goal::Debug(_)) {
            self.note_built_texts();
        }
        self.goal = goal;
        self.building = true;
        self.messages.clear();
        self.say(Status::Building, cx);
        // What is typed for the program is sent as its strings are. The answer comes while it is built.
        let runs = matches!(goal, Goal::Run | Goal::Debug(_));
        let declared = runs.then(|| self.ask_declared(&source, cx)).flatten();
        let toolchain = self.setup.toolchain.clone();
        let folder = self.setup.untitled_folder.join("check");
        let build = cx.background_spawn(async move {
            match goal {
                Goal::Check => compiler::check(&compiler, &source, &folder),
                Goal::Run | Goal::Build | Goal::Debug(_) => {
                    let debug = matches!(goal, Goal::Debug(_));
                    compiler::build(&compiler, toolchain.as_deref(), &source, debug)
                }
            }
        });
        cx.spawn_in(window, async move |this, cx| {
            let built = build.await;
            let strings = match declared {
                Some(answer) => answer.await.and_then(|declared| declared.strings),
                None => None,
            };
            let _ = this.update_in(cx, |this, window, cx| {
                this.strings = strings.unwrap_or(Encoding::Cp437);
                this.finish_build(built, window, cx);
            });
        })
        .detach();
    }

    /// Shows a build's result, and starts the program when it was built to run.
    pub(crate) fn finish_build(&mut self, built: compiler::Built, window: &mut Window, cx: &mut Context<Self>) {
        self.building = false;
        self.messages = built.messages;
        self.build_output = Some(built.output);
        if !self.programs.iter().any(|running| running.piped) {
            self.console = None;
        }
        self.show_output_text(window, cx);
        self.files_may_have_changed(cx);
        if !self.messages.is_empty() {
            self.show_bottom(BottomTab::Problems, cx);
        }
        let error = self.messages.iter().find(|m| m.severity == Severity::Error);
        self.status = match (self.goal, &built.executable, error) {
            (_, _, Some(error)) => Status::Error(status_label(error, self.is_in_front(error))),
            (Goal::Check, _, None) => Status::Note(match self.messages.len() {
                0 => "No errors found".into(),
                1 => "No errors found, 1 warning".into(),
                many => format!("No errors found, {many} warnings"),
            }),
            (Goal::Build, Some(exe), None) => Status::Note(format!("Built {}", name_of(exe))),
            (Goal::Run, Some(exe), None) => self.start_program(exe, None, window, cx),
            (Goal::Debug(first), Some(exe), None) => self.start_program(exe, Some(first), window, cx),
            (_, None, None) => Status::Problem("The build gave no program".into()),
        };
        cx.notify();
    }

    /// Starts a built program, with its console in the Output tab unless it has none or the user wants a window for it.
    /// With `first` the debugger starts it. The answer is what the status line then says.
    fn start_program(
        &mut self,
        exe: &Path,
        first: Option<First>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Status {
        let source = self.built.clone().unwrap_or_else(|| self.tab().path.clone());
        let options = self.run_options.get(&source, self.is_named(&source));
        let kind = kind_of(exe);
        // Only Windows opens a window for a program's console by itself.
        let piped = kind != Kind::Window && !(cfg!(windows) && options.own_window);
        if piped {
            // The Output tab shows one program.
            self.stop_where(|running| running.piped, window, cx);
        }
        let name = name_of(exe);
        let mut status = Status::Running(name.clone());
        let mut debug = None;
        if first.is_some() {
            // So do the debugger's panels.
            self.stop_where(|running| running.debug.is_some(), window, cx);
            match self.start_debugger(exe) {
                Ok(session) => debug = Some(session),
                Err(why) => status = Status::Undebugged(name.clone(), why),
            }
        }
        let program = match debug {
            Some(_) => None,
            None => match Program::start(exe, &options.arguments, piped) {
                Ok(program) => Some(program),
                Err(error) => return Status::Problem(format!("The program did not start: {error}")),
            },
        };
        let id = self.next_program;
        self.next_program += 1;
        self.programs.push(Running {
            id,
            name,
            source,
            exe: exe.to_path_buf(),
            arguments: options.arguments,
            piped,
            program,
            debug,
            encoding: self.strings,
            typed: Vec::new(),
            quiet: 0,
        });
        self.hollow_without_debugger();
        if piped {
            self.console = Some((id, ConsoleText::default()));
            self.program_input
                .update(cx, |input, cx| input.set_value("", window, cx));
            self.show_output_text(window, cx);
            // Elsewhere nothing says whether a program has a console, so the tab waits for its first text.
            if kind == Kind::Console {
                self.show_bottom(BottomTab::Output, cx);
                self.give_keys(self.program_input.focus_handle(cx), window, cx);
            }
        }
        let wait = if piped { CONSOLE_LOOK } else { WINDOW_LOOK };
        cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor().timer(wait).await;
                let look = this.update_in(cx, |this, window, cx| this.look_at_program(id, window, cx));
                if !look.unwrap_or(false) {
                    break;
                }
            }
        })
        .detach();
        if let Some(first) = first {
            self.begin_session(id, first, window, cx);
        }
        status
    }

    /// Shows what a program printed since the last look, and notices its end. The answer is whether to look again.
    fn look_at_program(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(ix) = self.programs.iter().position(|running| running.id == id) else {
            return false;
        };
        let running = &mut self.programs[ix];
        // Its end is asked for first: what it printed before that is in the pipe by then.
        let ended = running.ended();
        let (bytes, more) = running.read();
        running.quiet = if ended.is_some() && bytes.is_empty() {
            running.quiet + 1
        } else {
            0
        };
        let quiet = running.quiet;
        self.add_console_text(id, &bytes, window, cx);
        let Some(code) = ended else { return true };
        if more && quiet < QUIET_LOOKS {
            return true;
        }
        let name = &self.programs[ix].name;
        let line = match code {
            Ok(Some(0) | None) => format!("{name} ended"),
            Ok(Some(code)) => format!("{name} ended with exit code {code}"),
            Err(error) => format!("{name}: {error}"),
        };
        self.program_gone(ix, line, window, cx);
        false
    }

    /// Adds text of the program `id` to the Output tab.
    fn add_console_text(&mut self, id: u64, bytes: &[u8], window: &mut Window, cx: &mut Context<Self>) {
        let Some((_, console)) = self.console.as_mut().filter(|(of, _)| *of == id) else {
            return;
        };
        if bytes.is_empty() {
            return;
        }
        let first = console.text().is_empty();
        console.add(bytes);
        self.show_output_text(window, cx);
        if first && !(self.bottom_open && self.bottom_tab == BottomTab::Output) {
            self.show_bottom(BottomTab::Output, cx);
        }
    }

    /// Takes a program that ended from the list, and says `line` about it. The keys go back to the code if they were in
    /// its box.
    pub(super) fn program_gone(&mut self, ix: usize, line: String, window: &mut Window, cx: &mut Context<Self>) {
        let gone = self.programs.remove(ix);
        if gone.piped && self.program_input.focus_handle(cx).is_focused(window) {
            self.give_keys(self.tab().editor.focus_handle(cx), window, cx);
        }
        let about = match &self.status {
            Status::Running(name) | Status::Undebugged(name, _) => *name == gone.name,
            Status::Stopped(_) => gone.debug.is_some(),
            _ => false,
        };
        if about {
            self.status = Status::Ended(line);
        }
        if gone.debug.is_some() {
            self.session_over(window, cx);
        }
        self.hollow_without_debugger();
        cx.notify();
    }

    /// Ends the program at `ix` now, and shows what it had printed.
    pub(super) fn stop_at(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let running = &mut self.programs[ix];
        running.stop();
        let (id, line) = (running.id, format!("{} was stopped", running.name));
        let bytes = running.read().0;
        self.add_console_text(id, &bytes, window, cx);
        self.program_gone(ix, line, window, cx);
    }

    /// Ends the programs that `which` names.
    fn stop_where(&mut self, which: impl Fn(&Running) -> bool, window: &mut Window, cx: &mut Context<Self>) {
        while let Some(ix) = self.programs.iter().position(&which) {
            self.stop_at(ix, window, cx);
        }
    }

    /// Shift+F5: ends the program started last.
    pub(super) fn stop_program(&mut self, _: &StopProgram, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(last) = self.programs.len().checked_sub(1) {
            self.stop_at(last, window, cx);
        }
    }

    /// Ends the programs whose console is in the Output tab and one that runs with the debugger, when the window closes.
    pub(super) fn stop_consoles(&mut self) {
        self.programs.retain_mut(|running| {
            let ends = running.piped || running.debug.is_some();
            if ends {
                running.stop();
            }
            !ends
        });
    }

    /// The name of the program whose console is in the Output tab, while it runs.
    pub(super) fn program_in_output(&self) -> Option<String> {
        let running = self.programs.iter().find(|running| running.piped);
        running.map(|running| running.name.clone())
    }

    /// Enter in the box under the Output tab: gives the line to the program, and shows it as a console does.
    pub(super) fn type_to_program(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(running) = self.programs.iter_mut().find(|running| running.piped) else {
            return;
        };
        let line = self.program_input.read(cx).value().to_string();
        let Some(bytes) = typed_line(&line, running.encoding) else {
            let outside = |c: &char| typed_line(&c.to_string(), running.encoding).is_none();
            let character = line.chars().find(outside).unwrap_or(' ');
            let why = format!(
                "`{character}` was not sent: the program's strings are code page 437. The line $STRINGS:UTF8 allows it"
            );
            self.say(Status::Problem(why), cx);
            return;
        };
        let id = running.id;
        match &running.program {
            Some(program) => program.send(bytes.clone()),
            None => running.typed.push(bytes.clone()),
        }
        self.add_console_text(id, &bytes, window, cx);
        self.program_input
            .update(cx, |input, cx| input.set_value("", window, cx));
    }

    /// Puts the build's text and the program's in the Output tab. What the user selected stays selected, and the text
    /// follows its end only when that was in sight.
    fn show_output_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut text = self.build_output.clone().unwrap_or_default();
        if let Some((_, console)) = &self.console {
            if !text.is_empty() {
                text.push_str(if text.ends_with('\n') { "\n" } else { "\n\n" });
            }
            text.push_str(console.text());
        }
        if text == self.output_shown {
            return;
        }
        let shown = std::mem::replace(&mut self.output_shown, text);
        let text = &self.output_shown;
        let follows = &mut self.output_follows;
        self.output.update(cx, |state, cx| {
            let at_end = *follows.get_or_insert_with(|| {
                let lines = shown.split('\n').count();
                state.visible_row_range().is_none_or(|rows| rows.end >= lines)
            });
            let scroll = state.scroll_y_f64();
            if let Some(added) = text.strip_prefix(&shown).filter(|_| !shown.is_empty()) {
                let selected = state.selections();
                state.set_selected_range(shown.len()..shown.len(), cx);
                state.insert(added.to_string(), window, cx);
                state.set_selections(selected, cx);
            } else {
                state.set_value(text.clone(), window, cx);
            }
            // Past the end is the end.
            state.set_scroll_y_f64(if at_end { -1e9 } else { scroll }, cx);
        });
        cx.notify();
    }

    /// Run, Command Line: asks what the program gets as its command line.
    pub(super) fn ask_arguments(&mut self, _: &SetArguments, window: &mut Window, cx: &mut Context<Self>) {
        let path = match self.program_to_run() {
            Ok(path) => path,
            Err(why) => {
                self.say(Status::Problem(why), cx);
                return;
            }
        };
        let named = self.is_named(&path);
        let arguments = self.run_options.get(&path, named).arguments;
        let input = cx.new(|cx| InputState::new(window, cx).default_value(arguments));
        input.update(cx, |state, cx| state.select_all(window, cx));
        self.give_keys(input.focus_handle(cx), window, cx);
        let enter = cx.subscribe_in(&input, window, |this, _, event: &InputEvent, window, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) {
                this.keep_arguments(window, cx);
            }
        });
        self.go_to_line = None;
        self.rename = None;
        self.close_hint(cx);
        self.arguments = Some(ArgumentsQuestion {
            input,
            name: self.name_of_program(&path),
            of: (path, named),
            _enter: enter,
        });
        cx.notify();
    }

    /// Enter in the question for a command line: keeps it for this program.
    fn keep_arguments(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(question) = &self.arguments else { return };
        let arguments = question.input.read(cx).value().trim().to_string();
        let (path, named) = question.of.clone();
        self.close_arguments(&CloseArguments, window, cx);
        let options = Options {
            arguments,
            ..self.run_options.get(&path, named)
        };
        self.set_options(&path, named, options, cx);
    }

    /// Esc in the question for a command line: closes it, with nothing changed.
    pub(super) fn close_arguments(&mut self, _: &CloseArguments, window: &mut Window, cx: &mut Context<Self>) {
        self.arguments = None;
        self.give_keys(self.tab().editor.focus_handle(cx), window, cx);
        cx.notify();
    }

    /// Run, Console in Its Own Window: for the program in front, from its next start on.
    pub(super) fn toggle_own_console(&mut self, _: &OwnConsole, _: &mut Window, cx: &mut Context<Self>) {
        match self.program_to_run() {
            Ok(path) => {
                let named = self.is_named(&path);
                let mut options = self.run_options.get(&path, named);
                options.own_window = !options.own_window;
                self.set_options(&path, named, options, cx);
            }
            Err(why) => self.say(Status::Problem(why), cx),
        }
    }

    /// Keeps the options of a program.
    pub(super) fn set_options(&mut self, path: &Path, named: bool, options: Options, cx: &mut Context<Self>) {
        if let Err(error) = self.run_options.set(path, named, options) {
            let why = format!("How this program is run could not be kept for the next start: {error}");
            self.say(Status::Problem(why), cx);
        }
        cx.notify();
    }

    /// Save As gives a program its first own file: its options go along to `path`.
    pub(super) fn move_run_options(&mut self, ix: usize, path: &Path, cx: &mut Context<Self>) {
        let tab = &self.tabs[ix];
        if tab.named && !tab.scratch {
            return;
        }
        let options = self.run_options.get(&tab.path, tab.named);
        if options != Options::default() {
            self.set_options(path, true, options, cx);
        }
    }
}
