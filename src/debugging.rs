//! Running a program with the debugger: the session with the adapter, the commands that let the program go on, what a stop
//! shows, and the breakpoints as the window sets them (the OpenSpec change `debugger`). What moves and keeps the breakpoints
//! is in `breakpoints.rs`, the adapter's messages are in `dap_client.rs`, and what the debugger draws is in
//! `debug_panels.rs`.
//!
//! The adapter's lines are those of the text that was built, counted from 1. Here they are counted from 0, and
//! [`Ide::line_now`] finds them in the text as it is now (design D7).

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Arc, Weak};
use std::time::Duration;

use gpui_kit::*;
use serde_json::{Value, json};

use super::running::Running;
use super::tabs::Jump;
use super::{Goal, Ide, LeftTab, Panel, Status};
use crate::breakpoints::{LineMap, Mark, Moved};
use crate::dap_client::{DapClient, Incoming, RunCommand, answer};
use crate::files::{OnDisk, choose_encoding, decode, name_of, same_path};
use crate::lsp_client::Answer;
use crate::menus::{
    PauseProgram, RemoveBreakpoints, RunToCursor, ShowDebug, StepInto, StepOut, StepOver, StopAtErrors,
    ToggleBreakpoint,
};
use crate::program::{Console, Kind, Program, kind_of};

/// How long after a step the window still shows the stop before it, so that quick steps do not flicker (design D6).
const LINGER: Duration = Duration::from_millis(200);

/// How long the IDE may take to come to the front before it asks for attention in the taskbar.
const TO_FRONT: Duration = Duration::from_millis(500);

/// Where a program that is started with the debugger stops at first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum First {
    /// Where a breakpoint or an error stops it.
    Breakpoint,
    /// At its first statement.
    Statement,
    /// At the line in `run_to`.
    Line,
}

/// What a debugged program does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Doing {
    /// The debugger starts it.
    Starting,
    /// It runs.
    Running,
    /// It waits at a line.
    Stopped,
}

/// A SUB or FUNCTION that runs, or the main module.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    /// Its number at the adapter.
    pub id: i64,
    /// `SUB show`, `FUNCTION twice&` or `Main module`.
    pub name: String,
    /// Its file.
    pub path: PathBuf,
    /// The line it is at, in the text that was built.
    pub line: u32,
}

impl Frame {
    /// Reads a frame of the adapter.
    fn read(frame: &Value) -> Option<Self> {
        Some(Self {
            id: frame["id"].as_i64()?,
            name: frame["name"].as_str()?.to_string(),
            path: frame["source"]["path"].as_str()?.into(),
            line: line_of(&frame["line"])?,
        })
    }

    /// Where it is, for the status line.
    fn place(&self) -> String {
        match self.name.split_once(' ') {
            Some(("SUB" | "FUNCTION", name)) => format!("in {name}"),
            _ => "in the main module".into(),
        }
    }
}

/// A line of the adapter, counted from 0.
fn line_of(line: &Value) -> Option<u32> {
    u32::try_from(line.as_u64()?.checked_sub(1)?).ok()
}

/// A file of the program.
struct Built {
    path: PathBuf,
    /// Its text when the program was built.
    text: SharedString,
    /// Where its lines are in the text last asked about.
    now: RefCell<Option<(SharedString, Rc<LineMap>)>>,
}

/// A program that runs with the debugger.
pub struct Session {
    client: Arc<DapClient>,
    /// What the program does.
    pub doing: Doing,
    /// It counts each stop and each time the program goes on: an answer about an earlier moment is dropped.
    moment: u64,
    /// Whether the window still shows the stop before the step under way.
    lingers: bool,
    /// The program's process.
    process: Option<u32>,
    thread: i64,
    /// Whether the adapter takes breakpoints already.
    ready: bool,
    files: Vec<Built>,
    /// The line of Run to the Cursor, in the text that was built, until the program stops.
    run_to: Option<(PathBuf, u32)>,
    /// What runs, the innermost first, as at the last stop.
    pub frames: Vec<Frame>,
    /// The one that is shown.
    pub chosen: usize,
    /// What the status line says about the stop.
    pub says: String,
    /// Whether the keys were in the box for the program's input when it stopped.
    keys_back: bool,
    /// Its exit code, once it has ended.
    pub ended: Option<Option<i32>>,
}

impl Session {
    /// Whether the program is stopped, or was a moment ago and will be again: the window then shows the stop.
    pub fn shows_stop(&self) -> bool {
        self.ended.is_none() && (self.doing == Doing::Stopped || self.lingers)
    }

    /// The debugger, for a question about the stop. Only the session keeps it running.
    pub fn client(&self) -> Weak<DapClient> {
        Arc::downgrade(&self.client)
    }

    /// The number of the stop, or of the run after it.
    pub fn moment(&self) -> u64 {
        self.moment
    }

    /// The file of the program that `path` names.
    fn file(&self, path: &Path) -> Option<&Built> {
        self.files.iter().find(|file| same_path(&file.path, path))
    }

    /// Ends the program and the adapter, and waits for it.
    pub fn end(&self) {
        if self.ended.is_none() {
            self.client.end(self.process);
        }
    }
}

/// The files that the symbol file of `exe` lists: those the program was built from.
fn files_of(exe: &Path) -> Vec<PathBuf> {
    let mut symbols = exe.as_os_str().to_owned();
    symbols.push(".debug.json");
    let text = std::fs::read_to_string(symbols).unwrap_or_default();
    let symbols: Value = serde_json::from_str(&text).unwrap_or_default();
    let folder = exe.parent().unwrap_or(Path::new(""));
    let files = symbols["files"].as_array().into_iter().flatten();
    let paths = files.filter_map(|file| file["path"].as_str());
    paths.map(|path| folder.join(path)).collect()
}

/// The text of a file on disk; `None` when it cannot be read.
fn read_text(path: &Path) -> Option<String> {
    let file = OnDisk::read(path).ok()?;
    Some(decode(&file.bytes, choose_encoding(&file.bytes, None)).0)
}

impl Ide {
    /// The program that runs with the debugger.
    pub(super) fn debugged(&self) -> Option<&Running> {
        self.programs.iter().find(|running| running.debug.is_some())
    }

    /// The session with the debugger.
    pub(super) fn session(&self) -> Option<&Session> {
        self.debugged()?.debug.as_deref()
    }

    /// The session, to change it.
    pub(super) fn session_mut(&mut self) -> Option<&mut Session> {
        self.programs
            .iter_mut()
            .find_map(|running| running.debug.as_deref_mut())
    }

    /// What the debugged program does; `None` when there is none.
    pub(super) fn doing(&self) -> Option<Doing> {
        let session = self.session().filter(|session| session.ended.is_none())?;
        Some(session.doing)
    }

    /// Whether the window shows a stop.
    pub(super) fn shows_stop(&self) -> bool {
        self.session().is_some_and(Session::shows_stop)
    }

    // Starting.

    /// Notes the texts of the open files, which are those that are built now.
    pub(super) fn note_built_texts(&mut self) {
        let texts = self.tabs.iter().map(|tab| {
            // What is not saved is not built, but for a program never saved, which was written to its file.
            let text = if tab.named { &tab.saved.0 } else { &tab.seen };
            (tab.path.clone(), text.clone())
        });
        self.built_texts = texts.collect();
    }

    /// Starts the debugger for the built program `exe`. The error is why there is none.
    pub(super) fn start_debugger(&mut self, exe: &Path) -> Result<Box<Session>, String> {
        #[cfg(test)]
        let given = self.setup.debugger.as_ref().map(|give| give());
        #[cfg(not(test))]
        let given = None;
        let client = match (given, &self.setup.compiler) {
            (Some(client), _) => client,
            (None, Some(compiler)) => {
                DapClient::start(compiler, self.setup.toolchain.as_deref()).map_err(|error| error.to_string())?
            }
            (None, None) => return Err("no qb64rust was found".into()),
        };
        let mut paths = files_of(exe);
        if paths.is_empty() {
            paths.extend(self.built.clone());
        }
        let files = paths.into_iter().map(|path| {
            let open = self.built_texts.iter().find(|(open, _)| same_path(open, &path));
            let text = open.map(|(_, text)| text.clone());
            Built {
                text: text.unwrap_or_else(|| read_text(&path).unwrap_or_default().into()),
                path,
                now: RefCell::default(),
            }
        });
        let files: Vec<Built> = files.collect();
        self.breakpoints
            .hollow(|path| !files.iter().any(|file| same_path(&file.path, path)));
        Ok(Box::new(Session {
            client,
            doing: Doing::Starting,
            moment: 0,
            lingers: false,
            process: None,
            thread: 0,
            ready: false,
            files,
            run_to: None,
            frames: Vec::new(),
            chosen: 0,
            says: String::new(),
            keys_back: false,
            ended: None,
        }))
    }

    /// Lets the debugger start the program `id`, and listens to it until the end.
    pub(super) fn begin_session(&mut self, id: u64, first: First, window: &mut Window, cx: &mut Context<Self>) {
        let Some(running) = self.programs.iter_mut().find(|running| running.id == id) else {
            return;
        };
        let Some(session) = &mut running.debug else { return };
        if first == First::Line {
            session.run_to = self.run_to.take();
        }
        let client = session.client.clone();
        let launch = json!({
            "program": running.exe,
            "args": crate::program::words(&running.arguments),
            // The IDE starts the program, so that its console is the Output tab or a window (design D3).
            "console": "integratedTerminal",
            "stopOnEntry": first == First::Statement,
        });
        cx.spawn_in(window, async move |this, cx| {
            if let Err(why) = client.initialize().await {
                let _ = this.update_in(cx, |this, window, cx| this.run_undebugged(id, &why, window, cx));
                return;
            }
            let launched = client.request("launch", launch);
            let incoming = client.incoming.clone();
            // Only the session keeps the adapter running.
            drop(client);
            let _ = this.update_in(cx, |_, window, cx| {
                cx.spawn_in(window, async move |this, cx| {
                    let launched = answer(launched).await;
                    let _ = this.update_in(cx, |this, window, cx| this.launched(id, launched, window, cx));
                })
                .detach();
            });
            while let Ok(message) = incoming.recv().await {
                let gone = message == Incoming::Gone;
                let heard = this.update_in(cx, |this, window, cx| {
                    let known = this.debugged().is_some_and(|running| running.id == id);
                    if known {
                        this.debugger_says(id, message, window, cx);
                    }
                    known
                });
                if gone || !heard.unwrap_or(false) {
                    break;
                }
            }
        })
        .detach();
    }

    /// The debugger answered whether it has started the program `id`.
    fn launched(&mut self, id: u64, launched: Answer, window: &mut Window, cx: &mut Context<Self>) {
        if self.debugged().is_none_or(|running| running.id != id) {
            return;
        }
        if let Err(why) = launched {
            self.run_undebugged(id, &why, window, cx);
        } else if let Some(session) = self.session_mut()
            && session.doing == Doing::Starting
        {
            session.doing = Doing::Running;
            cx.notify();
        }
    }

    /// Runs the program `id` without the debugger, which cannot debug it: `why` (design D13).
    fn run_undebugged(&mut self, id: u64, why: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ix) = self.programs.iter().position(|running| running.id == id) else {
            return;
        };
        let running = &mut self.programs[ix];
        running.stop();
        running.debug = None;
        let started = Program::start(&running.exe, &running.arguments, running.piped);
        let name = running.name.clone();
        match started {
            Ok(program) => {
                running.started(program);
                self.status = Status::Undebugged(name, why.to_string());
                self.hollow_without_debugger();
                cx.notify();
            }
            Err(error) => {
                self.program_gone(ix, String::new(), window, cx);
                self.say(Status::Problem(format!("The program did not start: {error}")), cx);
            }
        }
    }

    /// Shows the breakpoints while no program is debugged: hollow as long as one runs, since it stops at none.
    pub(super) fn hollow_without_debugger(&mut self) {
        if self.session().is_none() {
            let runs = !self.programs.is_empty();
            self.breakpoints.hollow(|_| runs);
        }
    }

    /// Something that the adapter sends unasked.
    fn debugger_says(&mut self, id: u64, message: Incoming, window: &mut Window, cx: &mut Context<Self>) {
        let (name, body) = match message {
            Incoming::Run(run) => return self.run_for_debugger(&run),
            Incoming::Gone => return self.debugger_gone(id, window, cx),
            Incoming::Event(name, body) => (name, body),
        };
        let Some(session) = self.session_mut() else { return };
        match name.as_str() {
            "initialized" => self.configure(window, cx),
            "process" => {
                let process = body["systemProcessId"].as_u64();
                session.process = process.and_then(|process| u32::try_from(process).ok());
            }
            "stopped" => self.program_stopped(&body, window, cx),
            "breakpoint" => self.breakpoint_moved(&body["breakpoint"], cx),
            "exited" => {
                let code = body["exitCode"].as_i64();
                // Windows' codes are unsigned, and are shown as the system's own programs show them.
                #[allow(clippy::cast_possible_truncation)]
                let code = code.map(|code| code as i32);
                session.ended = Some(code);
                cx.notify();
            }
            "terminated" => {
                session.ended.get_or_insert(None);
                cx.notify();
            }
            _ => {}
        }
    }

    /// The adapter wants a command run that becomes the program. Its console is where it is without the debugger.
    fn run_for_debugger(&mut self, run: &RunCommand) {
        let Some(running) = self.programs.iter_mut().find(|running| running.debug.is_some()) else {
            return;
        };
        let console = match (running.piped, kind_of(&running.exe)) {
            (true, _) => Console::Piped,
            // The command is a console program, also where the program is not.
            (false, Kind::Window) => Console::None,
            (false, _) => Console::Own,
        };
        let started = Program::run(run, console);
        let answer = match &started {
            Ok(program) => Ok(program.number()),
            Err(error) => Err(error.to_string()),
        };
        if let Some(session) = &running.debug {
            session.client.answer_run(run, answer);
        }
        if let Ok(program) = started {
            running.started(program);
        }
    }

    /// The adapter ended though the program had not: the program is ended too.
    fn debugger_gone(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) {
        let ended = |session: &Session| session.ended.is_some() || session.doing == Doing::Starting;
        // While it starts, the answer to `launch` says so and the program is run without the debugger.
        if self.session().is_none_or(ended) {
            return;
        }
        let Some(ix) = self.programs.iter().position(|running| running.id == id) else {
            return;
        };
        let name = self.programs[ix].name.clone();
        self.stop_at(ix, window, cx);
        let why = format!("The debugger ended unexpectedly, so {name} was ended");
        self.say(Status::Problem(why), cx);
    }

    /// The debugged program is gone from the list: nothing of it is shown any more.
    pub(super) fn session_over(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.close_stop_panels(cx);
        self.values_are_gone(window, cx);
        cx.notify();
    }

    // Asking the debugger.

    /// Sends the debugger a request. `then` gets the answer, unless the session is over by then or, `at_stop`, the
    /// program went on.
    pub(super) fn ask_debugger(
        &self,
        (command, arguments): (&str, Value),
        at_stop: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
        then: impl FnOnce(&mut Self, Answer, &mut Window, &mut Context<Self>) + 'static,
    ) {
        let Some((running, session)) = self.debugged().zip(self.session()) else {
            return;
        };
        let (id, moment) = (running.id, session.moment);
        let asked = session.client.request(command, arguments);
        cx.spawn_in(window, async move |this, cx| {
            let answered = answer(asked).await;
            let _ = this.update_in(cx, |this, window, cx| {
                let same = this.debugged().is_some_and(|running| running.id == id)
                    && this
                        .session()
                        .is_some_and(|session| !at_stop || session.moment == moment);
                if same {
                    then(this, answered, window, cx);
                }
            });
        })
        .detach();
    }

    // Breakpoints.

    /// The adapter is ready to be told where to stop.
    fn configure(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(session) = self.session_mut() else { return };
        session.ready = true;
        let paths: Vec<PathBuf> = session.files.iter().map(|file| file.path.clone()).collect();
        let run_to = session.run_to.clone();
        for path in paths {
            let runs_to = run_to.as_ref().is_some_and(|(to, _)| same_path(to, &path));
            if runs_to || !self.breakpoints.of(&path).is_empty() {
                self.send_breakpoints(&path, window, cx);
            }
        }
        self.send_error_stops(window, cx);
        self.ask_debugger(("configurationDone", json!({})), false, window, cx, |_, _, _, _| {});
    }

    /// Tells the adapter whether an error stops the program.
    fn send_error_stops(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(source) = self.debugged().map(|running| running.source.clone()) else {
            return;
        };
        let ignored = self.run_options.get(&source, self.is_named(&source)).ignore_errors;
        let filters: &[&str] = if ignored { &[] } else { &["qbError"] };
        let request = ("setExceptionBreakpoints", json!({ "filters": filters }));
        self.ask_debugger(request, false, window, cx, |_, _, _, _| {});
    }

    /// Tells the adapter the breakpoints of a file of the program, and shows what it says about them.
    fn send_breakpoints(&mut self, path: &Path, window: &mut Window, cx: &mut Context<Self>) {
        let Some(session) = self.session().filter(|session| session.ready) else {
            return;
        };
        let Some(file) = session.file(path) else { return };
        let to_built = LineMap::new(&self.text_now(path), &file.text);
        let mut asked: Vec<(u32, Moved)> = Vec::new();
        for mark in self.breakpoints.of(path) {
            asked.push((mark.line, to_built.find(mark.line)));
        }
        let (known, new): (Vec<_>, Vec<_>) = asked.into_iter().partition(|(_, built)| !built.gone);
        let mut lines: Vec<Value> = known
            .iter()
            .map(|(_, built)| json!({ "line": built.line + 1 }))
            .collect();
        if let Some((_, line)) = session.run_to.as_ref().filter(|(to, _)| same_path(to, path)) {
            lines.push(json!({ "line": line + 1 }));
        }
        // A line that is not in the program cannot stop it.
        let hollow = |line: u32| Mark {
            line,
            hollow: true,
            number: None,
        };
        let new: Vec<_> = new.into_iter().map(|(line, _)| (line, hollow(line))).collect();
        self.breakpoints.answered(path, &new);
        let source = json!({ "path": path, "name": name_of(path) });
        let request = ("setBreakpoints", json!({ "source": source, "breakpoints": lines }));
        let path = path.to_path_buf();
        self.ask_debugger(request, false, window, cx, move |this, answered, _, cx| {
            let answered = answered.unwrap_or_default();
            let answers = known.iter().enumerate().map(|(ix, (line, _))| {
                let answer = &answered["breakpoints"][ix];
                let moved = line_of(&answer["line"]).map(|built| this.line_now(&path, built).line);
                let mark = Mark {
                    line: moved.unwrap_or(*line),
                    hollow: answer["verified"] != true,
                    number: answer["id"].as_i64(),
                };
                (*line, mark)
            });
            let answers: Vec<_> = answers.collect();
            this.breakpoints.answered(&path, &answers);
            this.keep_soon(cx);
            cx.notify();
        });
    }

    /// The adapter says that a breakpoint moved, or that the program has it now.
    fn breakpoint_moved(&mut self, breakpoint: &Value, cx: &mut Context<Self>) {
        let Some(number) = breakpoint["id"].as_i64() else {
            return;
        };
        let Some((path, mark)) = self.breakpoints.numbered(number) else {
            return;
        };
        let built = line_of(&breakpoint["line"]);
        let new = Mark {
            line: built.map_or(mark.line, |built| self.line_now(&path, built).line),
            hollow: breakpoint["verified"] != true,
            number: Some(number),
        };
        self.breakpoints.answered(&path, &[(mark.line, new)]);
        self.keep_soon(cx);
        cx.notify();
    }

    /// The breakpoints of a file are other ones than before, by the user or by an edit: they are kept, and a program that
    /// runs gets them at once.
    pub(super) fn breakpoints_changed(&mut self, path: &Path, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(session) = self.session()
            && session.ended.is_none()
        {
            if session.file(path).is_some() {
                self.send_breakpoints(path, window, cx);
            } else {
                self.breakpoints.hollow_in(path);
            }
        }
        self.hollow_without_debugger();
        self.keep_soon(cx);
        cx.notify();
    }

    /// F9: sets a breakpoint on the cursor's line, or removes the one that is there.
    pub(super) fn toggle_breakpoint(&mut self, _: &ToggleBreakpoint, window: &mut Window, cx: &mut Context<Self>) {
        let line = self.here(cx).line;
        self.toggle_breakpoint_on(line, window, cx);
    }

    /// Sets a breakpoint on a line of the file in front, or removes the one that is there.
    pub(super) fn toggle_breakpoint_on(&mut self, line: u32, window: &mut Window, cx: &mut Context<Self>) {
        if !self.basic_in_front(cx) {
            return;
        }
        // The lines are those of the text as it is now.
        self.text_changed(self.tab().id, window, cx);
        let tab = &self.tabs[self.front];
        let path = tab.path.clone();
        self.breakpoints.toggle(&path, tab.named, line);
        self.breakpoints_changed(&path, window, cx);
    }

    /// The ✕ of a row of the Breakpoints tab.
    pub(super) fn remove_breakpoint(&mut self, path: &Path, line: u32, window: &mut Window, cx: &mut Context<Self>) {
        self.breakpoints.remove(path, line);
        self.breakpoints_changed(path, window, cx);
    }

    /// Debug, Remove All Breakpoints.
    pub(super) fn remove_breakpoints(&mut self, _: &RemoveBreakpoints, window: &mut Window, cx: &mut Context<Self>) {
        let files: Vec<PathBuf> = self.breakpoints.files().map(|(path, _)| path.to_path_buf()).collect();
        self.breakpoints.remove_all();
        for path in files {
            self.breakpoints_changed(&path, window, cx);
        }
    }

    /// Debug, Stop Where an Error Happens: for the program in front, and for the next start of it too.
    pub(super) fn toggle_error_stops(&mut self, _: &StopAtErrors, window: &mut Window, cx: &mut Context<Self>) {
        match self.program_to_run() {
            Ok(path) => {
                let named = self.is_named(&path);
                let mut options = self.run_options.get(&path, named);
                options.ignore_errors = !options.ignore_errors;
                self.set_options(&path, named, options, cx);
                if self.debugged().is_some_and(|running| same_path(&running.source, &path))
                    && self.session().is_some_and(|session| session.ready)
                {
                    self.send_error_stops(window, cx);
                }
            }
            Err(why) => self.say(Status::Problem(why), cx),
        }
    }

    // Lines.

    /// The text of a file as it is now: the editor's, else the one on disk.
    fn text_now(&self, path: &Path) -> SharedString {
        match self.tab_of(path) {
            Some(ix) => self.tabs[ix].seen.clone(),
            None => self.text_of(path).into(),
        }
    }

    /// Where the line `line` of a file as it was built is now.
    pub(super) fn line_now(&self, path: &Path, line: u32) -> Moved {
        let Some(file) = self.session().and_then(|session| session.file(path)) else {
            return Moved { line, gone: false };
        };
        let now = self.text_now(path);
        let mut known = file.now.borrow_mut();
        if known.as_ref().is_none_or(|(text, _)| *text != now) {
            let map = Rc::new(LineMap::new(&file.text, &now));
            *known = Some((now, map));
        }
        known
            .as_ref()
            .map_or(Moved { line, gone: false }, |(_, map)| map.find(line))
    }

    /// Where the line of the chosen SUB is in the file `path` as it is now, and whether it is the line that runs next.
    pub(super) fn marked_line(&self, path: &Path) -> Option<(u32, bool)> {
        let session = self.session().filter(|session| session.shows_stop())?;
        let frame = session.frames.get(session.chosen)?;
        same_path(&frame.path, path).then(|| (self.line_now(path, frame.line).line, session.chosen == 0))
    }

    // Stops.

    /// The program stopped: asks where, and why when an error stopped it.
    fn program_stopped(&mut self, body: &Value, window: &mut Window, cx: &mut Context<Self>) {
        let Some(session) = self.session_mut() else { return };
        session.moment += 1;
        session.thread = body["threadId"].as_i64().unwrap_or(session.thread);
        let thread = json!({ "threadId": session.thread });
        // Whatever stopped it, the line of Run to the Cursor is no breakpoint any more.
        if let Some((path, _)) = session.run_to.take() {
            self.send_breakpoints(&path, window, cx);
        }
        let stack = ("stackTrace", thread.clone());
        if body["reason"] == "exception" {
            self.ask_debugger(
                ("exceptionInfo", thread),
                true,
                window,
                cx,
                move |this, info, window, cx| {
                    let error = info
                        .ok()
                        .and_then(|info| info["description"].as_str().map(str::to_string));
                    this.ask_debugger(stack, true, window, cx, move |this, stack, window, cx| {
                        this.show_stop(stack, error, window, cx);
                    });
                },
            );
        } else {
            self.ask_debugger(stack, true, window, cx, |this, stack, window, cx| {
                this.show_stop(stack, None, window, cx);
            });
        }
    }

    /// Shows where the program stopped: `stack` is the adapter's answer, `error` the error that stopped it.
    fn show_stop(&mut self, stack: Answer, error: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        let stack = stack.unwrap_or_default();
        let frames = stack["stackFrames"].as_array().into_iter().flatten();
        let frames: Vec<Frame> = frames.filter_map(Frame::read).collect();
        let place = frames.first().map(|frame| {
            let now = self.line_now(&frame.path, frame.line);
            let name = self.name_of_file(&frame.path);
            let changed = self
                .session()
                .and_then(|session| session.file(&frame.path))
                .is_some_and(|file| file.text != self.text_now(&frame.path));
            let changed = if changed {
                format!(". {name} was changed since the build")
            } else {
                String::new()
            };
            format!("Stopped at {name}, line {}, {}{changed}", now.line + 1, frame.place())
        });
        let place = place.unwrap_or_else(|| {
            "Stopped outside the program's own lines. Set a breakpoint and continue to stop at a line".into()
        });
        let says = match error {
            Some(error) => format!("{error}. {place}"),
            None => place,
        };
        // The box for the program's input takes nothing now.
        let typing = self.program_input.focus_handle(cx).is_focused(window);
        if typing {
            self.give_keys(self.tab().editor.focus_handle(cx), window, cx);
        }
        let Some(session) = self.session_mut() else { return };
        session.doing = Doing::Stopped;
        session.lingers = false;
        session.frames = frames;
        session.chosen = 0;
        session.keys_back = typing;
        session.says.clone_from(&says);
        self.status = Status::Stopped(says);
        self.open_stop_panels(cx);
        self.show_chosen_line(window, cx);
        self.read_values(cx);
        self.come_to_front(window, cx);
        cx.notify();
    }

    /// The name of a file: its tab's when it is open, since that of a program never saved is not its file's.
    pub(super) fn name_of_file(&self, path: &Path) -> String {
        self.tab_of(path)
            .map_or_else(|| name_of(path), |ix| self.tabs[ix].name())
    }

    /// Brings the line of the chosen SUB into view, with the cursor on it.
    pub(super) fn show_chosen_line(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(session) = self.session() else { return };
        let Some(frame) = session.frames.get(session.chosen) else {
            return;
        };
        let (path, line) = (frame.path.clone(), frame.line);
        let at = (self.line_now(&path, line).line, 0);
        if same_path(&path, &self.tab().path) {
            // The keys stay where they are, such as in the list of the variables.
            self.put_cursor(at, window, cx);
        } else {
            let jump = Jump {
                at: Some(at),
                ..Jump::default()
            };
            self.open_file(path, jump, window, cx);
        }
    }

    /// Brings the window to the front, or asks for attention when the system does not let it (design D12).
    fn come_to_front(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if window.is_window_active() {
            return;
        }
        window.activate_window();
        cx.spawn_in(window, async move |_, cx| {
            cx.background_executor().timer(TO_FRONT).await;
            let _ = cx.update(|window, _| {
                if !window.is_window_active() {
                    window.request_attention();
                }
            });
        })
        .detach();
    }

    // Going on.

    /// Lets the stopped program go on. `lingers` keeps what the stop shows for a moment.
    fn go_on(&mut self, command: &str, lingers: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(session) = self.session_mut().filter(|session| session.doing == Doing::Stopped) else {
            return;
        };
        session.moment += 1;
        session.doing = Doing::Running;
        session.lingers = lingers;
        let (moment, thread) = (session.moment, session.thread);
        let request = (command, json!({ "threadId": thread }));
        self.ask_debugger(request, true, window, cx, |this, answered, _, cx| {
            if let Err(why) = answered {
                // It is where it was.
                if let Some(session) = this.session_mut() {
                    session.doing = Doing::Stopped;
                    session.lingers = false;
                }
                this.read_values(cx);
                this.say(Status::Problem(format!("The program did not go on: {why}")), cx);
            }
        });
        self.values_are_past(window, cx);
        if !lingers {
            self.runs_on(window, cx);
            return;
        }
        cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(LINGER).await;
            let _ = this.update_in(cx, |this, window, cx| {
                let Some(session) = this.session_mut() else { return };
                if session.moment == moment && std::mem::take(&mut session.lingers) {
                    this.runs_on(window, cx);
                }
            });
        })
        .detach();
        cx.notify();
    }

    /// Shows that the program runs.
    fn runs_on(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(name) = self.debugged().map(|running| running.name.clone()) else {
            return;
        };
        self.status = Status::Running(name);
        let keys_back = self
            .session_mut()
            .is_some_and(|session| std::mem::take(&mut session.keys_back));
        if keys_back && self.tab().editor.focus_handle(cx).is_focused(window) {
            self.give_keys(self.program_input.focus_handle(cx), window, cx);
        }
        cx.notify();
    }

    /// F5 at a stop: the program goes on.
    pub(super) fn continue_program(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.go_on("continue", false, window, cx);
    }

    /// A step, or the start of the program, which then stops at its first statement.
    fn step(&mut self, command: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.session().is_some() {
            self.go_on(command, true, window, cx);
        } else {
            self.start_build(Goal::Debug(First::Statement), window, cx);
        }
    }

    /// F10: runs the line, with what it calls.
    pub(super) fn step_over(&mut self, _: &StepOver, window: &mut Window, cx: &mut Context<Self>) {
        self.step("next", window, cx);
    }

    /// F11: goes into the SUB or FUNCTION that the line calls.
    pub(super) fn step_into(&mut self, _: &StepInto, window: &mut Window, cx: &mut Context<Self>) {
        self.step("stepIn", window, cx);
    }

    /// Shift+F11: runs until the SUB or FUNCTION returns.
    pub(super) fn step_out(&mut self, _: &StepOut, window: &mut Window, cx: &mut Context<Self>) {
        if self.can_step_out() {
            self.go_on("stepOut", true, window, cx);
        }
    }

    /// Whether the program is stopped in a SUB or FUNCTION, and not in the main module.
    pub(super) fn can_step_out(&self) -> bool {
        self.shows_stop() && self.session().is_some_and(|session| session.frames.len() > 1)
    }

    /// Ctrl+F10: runs the program until it is at the cursor's line. It starts first when it does not run.
    pub(super) fn run_to_cursor(&mut self, _: &RunToCursor, window: &mut Window, cx: &mut Context<Self>) {
        if !self.basic_in_front(cx) {
            return;
        }
        self.text_changed(self.tab().id, window, cx);
        let (path, line) = (self.tab().path.clone(), self.here(cx).line);
        let Some(session) = self.session() else {
            self.run_to = Some((path, line));
            self.start_build(Goal::Debug(First::Line), window, cx);
            return;
        };
        if session.ended.is_some() || !session.ready {
            return;
        }
        let built = session
            .file(&path)
            .map(|file| LineMap::new(&self.tab().seen, &file.text).find(line));
        let Some(built) = built.filter(|built| !built.gone) else {
            let why = "This line is not in the program that runs";
            self.say(Status::Problem(why.into()), cx);
            return;
        };
        if let Some(session) = self.session_mut() {
            session.run_to = Some((path.clone(), built.line));
        }
        self.send_breakpoints(&path, window, cx);
        self.go_on("continue", false, window, cx);
    }

    /// Pause: stops the program at the line it is at.
    pub(super) fn pause(&mut self, _: &PauseProgram, window: &mut Window, cx: &mut Context<Self>) {
        if self.doing() != Some(Doing::Running) {
            return;
        }
        // Before its first stop the program's thread is not known.
        self.ask_debugger(("threads", json!({})), true, window, cx, |this, threads, window, cx| {
            let known = this.session().map_or(0, |session| session.thread);
            let thread = threads.ok().and_then(|threads| threads["threads"][0]["id"].as_i64());
            let request = ("pause", json!({ "threadId": thread.unwrap_or(known) }));
            this.ask_debugger(request, true, window, cx, |this, paused, _, cx| {
                if let Err(why) = paused {
                    this.say(Status::Problem(format!("The program was not paused: {why}")), cx);
                }
            });
        });
    }

    // Panels.

    /// View, Run and Debug: the call stack and the breakpoints.
    pub(super) fn show_debug(&mut self, _: &ShowDebug, _: &mut Window, cx: &mut Context<Self>) {
        self.open_left(LeftTab::Debug, cx);
    }

    /// Opens the left panel on the view `tab`.
    pub(super) fn open_left(&mut self, tab: LeftTab, cx: &mut Context<Self>) {
        let was_open = self.is_open(Panel::Left);
        self.left_open = true;
        if !was_open || self.left_tab != tab {
            self.left_tab = tab;
            self.closed_texts.clear();
            self.ask_subs_now(cx);
        }
        self.files_opened();
        cx.notify();
    }

    /// Starts `built` with the debugger, as if its build had just ended, for the window's tests.
    #[cfg(test)]
    pub(crate) fn debug_built(
        &mut self,
        built: crate::compiler::Built,
        first: First,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.built = self.program_to_run().ok();
        self.goal = Goal::Debug(first);
        self.note_built_texts();
        self.finish_build(built, window, cx);
    }
}
