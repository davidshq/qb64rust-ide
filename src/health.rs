//! The check of the installation: the compiler, the C++ toolchain, the language server, the debugger, the help and a small
//! build, each with what to do when it fails (design D7 of the OpenSpec change `windows-installer`). Nothing here knows
//! about the window, which shows the report as a page; `--check` writes it to a file.

use std::future::Future;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::process::{Command, Stdio};
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

use serde_json::Value;

use crate::book::{Book, CONTENTS};
use crate::compiler::{self, build_command, executable_for, no_console_window};
use crate::dap_client::DapClient;
use crate::lsp_client::LspClient;
use crate::new_version::Version;
use crate::setup::Setup;

/// The QB64Rust the installer carries, which the IDE is made for.
const PINNED: &str = include_str!("../installer/qb64rust.json");

/// The characters that can make every build fail when the compiler's or the toolchain's path has them, beside those
/// that are not ASCII. `installer/README.md` has the measurements. The installer refuses them too: `Unbuildable` in
/// `installer/qb64rust-ide.iss`.
const UNBUILDABLE: &str = "$&;#='";

/// How long a question to the compiler or the server may take.
const QUESTION: Duration = Duration::from_secs(30);

/// How long the small build may take. The first one compiles QB64Rust's own library too.
const BUILD: Duration = Duration::from_secs(300);

/// How long the small program may take.
const RUN: Duration = Duration::from_secs(30);

/// What the small program prints.
const GREETING: &str = "QB64Rust works";

/// What a virus scanner may do, for the advice.
const SCANNER: &str = "A virus scanner may have stopped it. Look at its list of what it stopped, and allow the folders of the IDE and of \
     your programs.";

/// What the IDE needs of the language server, by the name in its capabilities, and what does not work without it.
const NEEDED: [(&str, &str); 13] = [
    ("semanticTokensProvider", "the colors of the code"),
    ("foldingRangeProvider", "folding"),
    ("selectionRangeProvider", "Expand Selection and Shrink Selection"),
    (
        "documentOnTypeFormattingProvider",
        "the closing line of a block after Enter",
    ),
    ("completionProvider", "completion"),
    ("hoverProvider", "the help under the mouse pointer"),
    ("signatureHelpProvider", "Parameter Hint"),
    ("definitionProvider", "going to a definition"),
    ("referencesProvider", "Find All Uses"),
    ("workspaceSymbolProvider", "the list of SUBs"),
    ("renameProvider", "Rename"),
    ("codeActionProvider", "Quick Fix"),
    ("documentFormattingProvider", "Format This File"),
];

/// The version of QB64Rust the IDE is made for.
pub fn made_for() -> Version {
    let pinned: Value = serde_json::from_str(PINNED).unwrap_or_default();
    pinned["version"].as_str().and_then(Version::read).unwrap_or_default()
}

/// How a part of the installation is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    /// It works.
    Works,
    /// It does not.
    Failed,
    /// It rests on a part that failed.
    NotChecked,
    /// Its check is under way.
    Running,
}

impl State {
    /// Its name in the report.
    fn name(self) -> &'static str {
        match self {
            State::Works => "works",
            State::Failed => "failed",
            State::NotChecked => "not checked",
            State::Running => "running…",
        }
    }
}

/// A part of the installation, as it was found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part {
    /// Its name.
    pub name: &'static str,
    /// How it is.
    pub state: State,
    /// Where it was found, its version, and why it failed.
    pub found: Vec<String>,
    /// What the user can do about it.
    pub advice: String,
}

impl Part {
    /// A part with no advice.
    fn new(name: &'static str, state: State, found: Vec<String>) -> Self {
        let advice = String::new();
        Self {
            name,
            state,
            found,
            advice,
        }
    }

    /// A part that failed.
    fn failed(name: &'static str, why: impl Into<String>, advice: impl Into<String>) -> Self {
        Self {
            advice: advice.into(),
            ..Self::new(name, State::Failed, vec![why.into()])
        }
    }

    /// A part that rests on another one that failed.
    fn not_checked(name: &'static str, on: &str) -> Self {
        Self::new(name, State::NotChecked, vec![format!("It needs {on}.")])
    }
}

/// Why the small build failed, and what to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unbuilt {
    /// The reason.
    pub why: String,
    /// The advice.
    pub advice: String,
}

/// The answer to come of the small build.
pub type SmallBuild = Pin<Box<dyn Future<Output = Result<(), Unbuilt>> + Send>>;

/// How the programs of the installation are asked. A test gives a stand-in.
pub trait Probes: Send + Sync {
    /// The version `compiler` says it has.
    fn version(&self, compiler: &Path) -> Result<String, String>;
    /// The folder of the C++ toolchain that `compiler` uses, given the IDE's own if there is one.
    fn toolchain(&self, compiler: &Path, given: Option<&Path>) -> Result<PathBuf, String>;
    /// The capabilities of the language server.
    fn server(&self, compiler: &Path) -> Result<Value, String>;
    /// Whether the debugger starts, given the IDE's own toolchain if there is one.
    fn debugger(&self, compiler: &Path, given: Option<&Path>) -> Result<(), String>;
    /// Builds and runs a small program.
    fn build(&self, compiler: &Path, given: Option<&Path>) -> SmallBuild;
}

/// Asks the real programs.
pub struct SystemProbes;

impl Probes for SystemProbes {
    /// Runs `qb64rust --version`, which prints its name and its version.
    fn version(&self, compiler: &Path) -> Result<String, String> {
        let mut command = Command::new(compiler);
        command.arg("--version");
        Ok(version_in(&answer(command)?).to_string())
    }

    /// Runs `qb64rust toolchain path`, whose first line is the folder.
    fn toolchain(&self, compiler: &Path, given: Option<&Path>) -> Result<PathBuf, String> {
        let mut command = Command::new(compiler);
        command.args(["toolchain", "path"]);
        if let Some(given) = given {
            command.env(compiler::TOOLCHAIN_VARIABLE, given);
        }
        let text = answer(command)?;
        Ok(text.lines().next().unwrap_or_default().trim().into())
    }

    /// Starts a server of its own, and ends it when it has answered.
    fn server(&self, compiler: &Path) -> Result<Value, String> {
        let compiler = compiler.to_path_buf();
        within_question(move || {
            let client = LspClient::start(&compiler, &std::env::temp_dir());
            match client {
                Ok(client) => Ok(client.capabilities.clone()),
                Err(error) => Err(format!("It did not start: {error}")),
            }
        })
    }

    /// Starts a debugger of its own, and ends it when it has answered.
    fn debugger(&self, compiler: &Path, given: Option<&Path>) -> Result<(), String> {
        let (compiler, given) = (compiler.to_path_buf(), given.map(Path::to_path_buf));
        within_question(move || {
            let client = DapClient::start(&compiler, given.as_deref());
            let client = client.map_err(|error| format!("It did not start: {error}"))?;
            smol::block_on(client.initialize())
        })
    }

    /// Builds and runs the program in a folder of its own under the temporary one.
    fn build(&self, compiler: &Path, given: Option<&Path>) -> SmallBuild {
        let (compiler, given) = (compiler.to_path_buf(), given.map(Path::to_path_buf));
        Box::pin(async move {
            let folder = std::env::temp_dir()
                .join("qb64rust-ide")
                .join(format!("small-build-{}", std::process::id()));
            let built = build_and_run(&compiler, given.as_deref(), &folder, BUILD);
            let _ = std::fs::remove_dir_all(&folder);
            built
        })
    }
}

/// The answer of `ask`, when it comes in time. A program that never answers keeps the thread, and not the check.
fn within_question<T: Send + 'static>(ask: impl FnOnce() -> Result<T, String> + Send + 'static) -> Result<T, String> {
    let (send, answered) = channel();
    std::thread::spawn(move || {
        let _ = send.send(ask());
    });
    let late = |_| Err(format!("It did not answer within {} seconds.", QUESTION.as_secs()));
    answered.recv_timeout(QUESTION).unwrap_or_else(late)
}

/// How a program that was run with a time limit ended.
enum Ended {
    /// By itself: whether it succeeded, and what it printed.
    Itself(bool, String),
    /// It was stopped at the limit.
    Stopped,
}

/// Runs a program with no window and no input, for `limit` at most.
fn run(mut command: Command, limit: Duration) -> std::io::Result<Ended> {
    no_console_window(&mut command);
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = command.spawn()?;
    let (send, printed) = channel();
    let pipes: [Option<Box<dyn Read + Send>>; 2] = [
        child.stdout.take().map(|pipe| Box::new(pipe) as _),
        child.stderr.take().map(|pipe| Box::new(pipe) as _),
    ];
    for (ix, mut pipe) in pipes.into_iter().flatten().enumerate() {
        let send = send.clone();
        std::thread::spawn(move || {
            let mut bytes = Vec::new();
            let _ = pipe.read_to_end(&mut bytes);
            let _ = send.send((ix, bytes));
        });
    }
    drop(send);
    let started = Instant::now();
    loop {
        if let Some(status) = child.try_wait()? {
            // The pipes close with the program, unless a program it started lives on.
            let mut texts: Vec<_> = (0..2)
                .map_while(|_| printed.recv_timeout(Duration::from_secs(5)).ok())
                .collect();
            texts.sort();
            let text = texts.iter().map(|(_, bytes)| String::from_utf8_lossy(bytes)).collect();
            return Ok(Ended::Itself(status.success(), text));
        }
        if started.elapsed() > limit {
            stop_with_children(&mut child);
            return Ok(Ended::Stopped);
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Stops a program and, on Windows, the programs it started: a build runs `make`, and that the C++ compiler.
fn stop_with_children(child: &mut std::process::Child) {
    #[cfg(windows)]
    {
        let mut command = Command::new(system_program("taskkill.exe"));
        command.args(["/T", "/F", "/PID", &child.id().to_string()]);
        command.stdout(Stdio::null()).stderr(Stdio::null());
        no_console_window(&mut command);
        let _ = command.status();
    }
    let _ = child.kill();
    let _ = child.wait();
}

/// One of Windows' own programs, by its full path, so that no other program of that name on `PATH` is run.
#[cfg(windows)]
pub fn system_program(name: &str) -> PathBuf {
    let windows = std::env::var_os("SystemRoot").map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from);
    windows.join("System32").join(name)
}

/// What a question to the compiler prints, or why there is no answer.
fn answer(command: Command) -> Result<String, String> {
    match run(command, QUESTION) {
        Ok(Ended::Itself(true, text)) => Ok(text),
        Ok(Ended::Itself(false, text)) => Err(last_lines(&text)),
        Ok(Ended::Stopped) => Err(format!("It did not answer within {} seconds.", QUESTION.as_secs())),
        Err(error) => Err(format!("It did not start: {error}")),
    }
}

/// The version in what `qb64rust --version` prints: the last word of its first line. A warning may follow it.
fn version_in(text: &str) -> &str {
    let line = text.lines().next().unwrap_or_default();
    line.split_whitespace().last().unwrap_or_default()
}

/// The last lines of what a program printed, for a reason.
fn last_lines(text: &str) -> String {
    let lines: Vec<&str> = text.lines().map(str::trim).filter(|line| !line.is_empty()).collect();
    if lines.is_empty() {
        return "It ended with an error and printed nothing.".into();
    }
    lines[lines.len().saturating_sub(3)..].join(" ")
}

/// Builds the small program in `folder` with `compiler`, for `limit` at most, runs it and compares what it prints.
fn build_and_run(compiler: &Path, given: Option<&Path>, folder: &Path, limit: Duration) -> Result<(), Unbuilt> {
    let unbuilt = |why: String, advice: &str| Unbuilt {
        why,
        advice: advice.into(),
    };
    let source = folder.join("check.bas");
    std::fs::create_dir_all(folder)
        .and_then(|()| std::fs::write(&source, format!("$CONSOLE:ONLY\nPRINT \"{GREETING}\"\nSYSTEM\n")))
        .map_err(|error| {
            unbuilt(
                format!("The program could not be written to {}: {error}", folder.display()),
                "Make room on the disk, or allow writing to that folder.",
            )
        })?;
    match run(build_command(compiler, given, &source, false), limit) {
        Ok(Ended::Itself(true, _)) => {}
        Ok(Ended::Itself(false, text)) => {
            let advice = format!("Install the IDE again. If that does not help: {SCANNER}");
            return Err(unbuilt(format!("The build failed: {}", last_lines(&text)), &advice));
        }
        Ok(Ended::Stopped) => {
            let minutes = limit.as_secs().div_ceil(60);
            return Err(unbuilt(
                format!("The build had not ended after {minutes} minutes and was stopped."),
                "Try again when the computer has less to do. A virus scanner that looks at each file can also make it this slow.",
            ));
        }
        Err(error) => return Err(unbuilt(format!("The compiler did not start: {error}"), SCANNER)),
    }
    match run(Command::new(executable_for(&source)), RUN) {
        Ok(Ended::Itself(_, text)) if text.trim() == GREETING => Ok(()),
        Ok(Ended::Itself(_, text)) => Err(unbuilt(
            format!("The program was built, but printed `{}`.", text.trim()),
            SCANNER,
        )),
        Ok(Ended::Stopped) => Err(unbuilt(
            "The program was built, but did not end and was stopped.".into(),
            SCANNER,
        )),
        Err(error) => Err(unbuilt(
            format!("The program was built, but did not start: {error}"),
            SCANNER,
        )),
    }
}

/// The first character of a path that can make a build fail.
fn unbuildable_in(path: &Path) -> Option<char> {
    let path = path.to_string_lossy();
    path.chars().find(|c| UNBUILDABLE.contains(*c) || !c.is_ascii())
}

/// What is checked.
#[derive(Clone)]
pub struct Installation {
    compiler: Option<PathBuf>,
    toolchain: Option<PathBuf>,
    reference: Option<PathBuf>,
}

impl Installation {
    /// The installation a window was set up with.
    pub fn of(setup: &Setup) -> Self {
        Self {
            compiler: setup.compiler.clone(),
            toolchain: setup.toolchain.clone(),
            reference: setup.reference.clone(),
        }
    }

    /// Checks all but the small build, which is given as running, or as not checked when it cannot be.
    pub fn first_parts(&self, probes: &dyn Probes) -> Vec<Part> {
        let compiler = self.compiler_part(probes);
        let compiler_works = compiler.state == State::Works;
        let (toolchain, server) = match &self.compiler {
            Some(path) if compiler_works => (self.toolchain_part(path, probes), server_part(path, probes)),
            _ => (
                Part::not_checked("C++ toolchain", "the compiler"),
                Part::not_checked("Language server", "the compiler"),
            ),
        };
        let debugger = match (&self.compiler, toolchain.state) {
            (Some(path), State::Works) => debugger_part(path, self.toolchain.as_deref(), probes),
            _ if compiler_works => Part::not_checked("Debugger", "the C++ toolchain"),
            _ => Part::not_checked("Debugger", "the compiler"),
        };
        let build = match (compiler_works, toolchain.state) {
            (false, _) => Part::not_checked("A small build", "the compiler"),
            (_, State::Works) => Part::new(
                "A small build",
                State::Running,
                vec!["The first build can take about half a minute.".into()],
            ),
            _ => Part::not_checked("A small build", "the C++ toolchain"),
        };
        vec![compiler, toolchain, server, debugger, self.help_part(), build]
    }

    /// Ends the small build, if it was given as running.
    pub async fn last_part(&self, parts: &mut [Part], probes: &dyn Probes) {
        let build = parts.iter_mut().find(|part| part.state == State::Running);
        let (Some(part), Some(compiler)) = (build, &self.compiler) else {
            return;
        };
        *part = match probes.build(compiler, self.toolchain.as_deref()).await {
            Ok(()) => Part::new(
                part.name,
                State::Works,
                vec!["A program was built, and ran.".to_string()],
            ),
            Err(unbuilt) => match self.odd_folder(compiler, probes) {
                None => Part::failed(part.name, unbuilt.why, unbuilt.advice),
                Some((folder, c)) => {
                    let why = format!(
                        "Programs cannot be built when a path has `{c}` in it, as `{}` has.",
                        folder.display()
                    );
                    let advice = format!("Install the IDE in another folder, whose path has no `{c}`.");
                    let mut part = Part::failed(part.name, why, advice);
                    part.found.push(unbuilt.why);
                    part
                }
            },
        };
    }

    /// The folder of the compiler or of the toolchain whose path can make a build fail, with the first character that does.
    /// Some fail in only one of the two, so this explains a failure and does not foretell one.
    fn odd_folder(&self, compiler: &Path, probes: &dyn Probes) -> Option<(PathBuf, char)> {
        let toolchain = probes.toolchain(compiler, self.toolchain.as_deref()).ok();
        let folders = [compiler.parent().map(Path::to_path_buf), toolchain];
        folders
            .into_iter()
            .flatten()
            .find_map(|folder| unbuildable_in(&folder).map(|c| (folder, c)))
    }

    /// The compiler: found, running, and how its version compares with the one the IDE is made for.
    fn compiler_part(&self, probes: &dyn Probes) -> Part {
        let name = "Compiler";
        let Some(path) = &self.compiler else {
            return Part::failed(
                name,
                compiler::where_looked(),
                format!(
                    "Install the IDE again, or name a `qb64rust` in the variable `{}`.",
                    compiler::COMPILER_VARIABLE
                ),
            );
        };
        let place = format!("`{}`", path.display());
        match probes.version(path) {
            Ok(version) => {
                let mut found = vec![place, format!("Version {version}")];
                let made_for = made_for();
                if Version::read(&version).is_some_and(|version| version < made_for) {
                    found.push(format!(
                        "It is older than QB64Rust {made_for}, which this IDE is made for. The language server below says what \
                         does not work with it."
                    ));
                }
                Part::new(name, State::Works, found)
            }
            Err(why) => {
                let mut part = Part::failed(name, place, format!("Install the IDE again. {SCANNER}"));
                part.found.push(why);
                part
            }
        }
    }

    /// The toolchain, as the compiler finds it.
    fn toolchain_part(&self, compiler: &Path, probes: &dyn Probes) -> Part {
        let name = "C++ toolchain";
        match probes.toolchain(compiler, self.toolchain.as_deref()) {
            Ok(folder) => Part::new(name, State::Works, vec![format!("`{}`", folder.display())]),
            Err(why) => Part::failed(
                name,
                format!("The C++ toolchain is missing. {why}"),
                "Installing the IDE again brings it back.",
            ),
        }
    }

    /// The help: its list of words, the page of a word and the tutorial can be read.
    fn help_part(&self) -> Part {
        let name = "Help";
        let again = "Installing the IDE again brings it back.";
        let Some(entries) = &self.reference else {
            return Part::failed(name, "The pages of the help were not found.", again);
        };
        let book = Book::of(Some(entries));
        let readable = |address: &str| book.page(address).is_some_and(|page| !page.text.trim().is_empty());
        let contents = book.page(CONTENTS).map_or_else(String::new, |page| page.text);
        let chapter = contents
            .split("](")
            .filter_map(|rest| rest.split_once(')'))
            .map(|(link, _)| link)
            .find(|link| link.starts_with("guide/tutorial/"));
        let missing = if book.words().is_empty() {
            Some("the list of words")
        } else if !readable("reference/entries/print.md") {
            Some("the page of PRINT")
        } else if !chapter.is_some_and(readable) {
            Some("the tutorial")
        } else {
            None
        };
        // The folder that holds `reference` and `guide`.
        let folder = entries.ancestors().nth(2).unwrap_or(entries).display();
        match missing {
            None => Part::new(name, State::Works, vec![format!("`{folder}`")]),
            Some(what) => Part::failed(name, format!("In `{folder}`, {what} could not be read."), again),
        }
    }
}

/// The language server: started, and what the IDE uses that it does not have.
fn server_part(compiler: &Path, probes: &dyn Probes) -> Part {
    let name = "Language server";
    match probes.server(compiler) {
        Ok(able) => {
            let lacks = |key: &str| matches!(able.get(key), None | Some(Value::Null | Value::Bool(false)));
            let missing: Vec<&str> = NEEDED
                .iter()
                .filter(|(key, _)| lacks(key))
                .map(|(_, what)| *what)
                .collect();
            let found = if missing.is_empty() {
                "It started and answered.".to_string()
            } else {
                format!(
                    "It started and answered. With this version of QB64Rust these do not work: {}.",
                    missing.join(", ")
                )
            };
            Part::new(name, State::Works, vec![found])
        }
        Err(why) => Part::failed(name, why, format!("Install the IDE again. {SCANNER}")),
    }
}

/// The debugger: started, or why not, with what works without it.
fn debugger_part(compiler: &Path, given: Option<&Path>, probes: &dyn Probes) -> Part {
    let name = "Debugger";
    match probes.debugger(compiler, given) {
        Ok(()) => Part::new(name, State::Works, vec!["It started and answered.".into()]),
        Err(why) => Part::failed(
            name,
            why,
            "Ctrl+F5 runs programs without it. Installing the IDE again brings it back.",
        ),
    }
}

/// The report as a page of the Help tab.
pub fn page(parts: &[Part]) -> String {
    let mut text = String::from("# Check the installation\n");
    for part in parts {
        text.push_str(&format!("\n## {}: {}\n", part.name, part.state.name()));
        for line in &part.found {
            text.push_str(&format!("\n{line}\n"));
        }
        if !part.advice.is_empty() {
            text.push_str(&format!("\n**What to do:** {}\n", part.advice));
        }
    }
    text
}

/// The report as plain text.
fn plain(parts: &[Part]) -> String {
    let mut text = format!(
        "QB64Rust IDE {}, made for QB64Rust {}\n",
        env!("CARGO_PKG_VERSION"),
        made_for()
    );
    for part in parts {
        text.push_str(&format!("\n{}: {}\n", part.name, part.state.name()));
        for line in &part.found {
            text.push_str(&format!("  {}\n", line.replace('`', "")));
        }
        if !part.advice.is_empty() {
            text.push_str(&format!("  What to do: {}\n", part.advice.replace('`', "")));
        }
    }
    text
}

/// Checks everything, writes the report to `file`, and gives the exit code: 0 when every part works, else 1.
pub fn check_to_file(installation: &Installation, probes: &dyn Probes, file: &Path) -> i32 {
    let mut parts = installation.first_parts(probes);
    smol::block_on(installation.last_part(&mut parts, probes));
    let written = std::fs::write(file, plain(&parts));
    let works = parts.iter().all(|part| part.state == State::Works);
    i32::from(!works || written.is_err())
}

#[cfg(test)]
pub mod tests {
    use std::sync::{Arc, Mutex};

    use serde_json::json;

    use super::*;
    use crate::book::tests::fill;
    use crate::window_tests::Scratch;

    /// An installation whose programs answer as a test says.
    pub struct StandIns {
        /// The compiler's version.
        pub version: Result<String, String>,
        /// The toolchain's folder.
        pub toolchain: Result<PathBuf, String>,
        /// The server's capabilities.
        pub server: Result<Value, String>,
        /// Whether the debugger starts.
        pub debugger: Result<(), String>,
        /// What the small build gives; it ends when something is sent.
        pub build: smol::channel::Receiver<Result<(), Unbuilt>>,
        /// How often it was started.
        pub builds: Mutex<usize>,
    }

    /// What ends the small build of [`StandIns`].
    pub type EndBuild = smol::channel::Sender<Result<(), Unbuilt>>;

    impl StandIns {
        /// Everything works, once the small build is ended with what is sent.
        pub fn working() -> (Self, EndBuild) {
            let (end, build) = smol::channel::unbounded();
            let able = NEEDED.iter().map(|(key, _)| ((*key).to_string(), json!(true)));
            let stand_ins = Self {
                version: Ok(made_for().to_string()),
                toolchain: Ok("C:/ide/toolchain".into()),
                server: Ok(Value::Object(able.collect())),
                debugger: Ok(()),
                build,
                builds: Mutex::new(0),
            };
            (stand_ins, end)
        }
    }

    impl Probes for StandIns {
        /// The version given.
        fn version(&self, _: &Path) -> Result<String, String> {
            self.version.clone()
        }

        /// The folder given.
        fn toolchain(&self, _: &Path, _: Option<&Path>) -> Result<PathBuf, String> {
            self.toolchain.clone()
        }

        /// The capabilities given.
        fn server(&self, _: &Path) -> Result<Value, String> {
            self.server.clone()
        }

        /// The answer given.
        fn debugger(&self, _: &Path, _: Option<&Path>) -> Result<(), String> {
            self.debugger.clone()
        }

        /// What the test sends.
        fn build(&self, _: &Path, _: Option<&Path>) -> SmallBuild {
            *self.builds.lock().unwrap() += 1;
            let build = self.build.clone();
            Box::pin(async move { build.recv().await.expect("the test ends the build") })
        }
    }

    /// An installation with the small book as its help.
    fn installation(scratch: &Scratch) -> Installation {
        fill(&scratch.0);
        // The small book's pages call a chapter by its own name.
        Installation {
            compiler: Some("C:/ide/qb64rust/qb64rust.exe".into()),
            toolchain: Some("C:/ide/toolchain".into()),
            reference: Some(scratch.0.join("reference").join("entries")),
        }
    }

    /// The states of the six parts of a check that `change` made fail somewhere, and the text of the page.
    fn checked(change: impl FnOnce(&mut Installation, &mut StandIns)) -> ([State; 6], String) {
        let scratch = Scratch::new();
        let mut installation = installation(&scratch);
        let (mut probes, end) = StandIns::working();
        end.try_send(Ok(())).unwrap();
        change(&mut installation, &mut probes);
        let mut parts = installation.first_parts(&probes);
        smol::block_on(installation.last_part(&mut parts, &probes));
        let states: Vec<State> = parts.iter().map(|part| part.state).collect();
        (states.try_into().unwrap(), page(&parts))
    }

    use State::{Failed, NotChecked, Works};

    #[test]
    fn everything_works() {
        let (states, page) = checked(|_, _| {});
        assert_eq!(states, [Works; 6], "{page}");
        assert!(page.contains("C:/ide/qb64rust/qb64rust.exe"), "{page}");
        assert!(page.contains(&format!("Version {}", made_for())), "{page}");
        assert!(!page.contains("What to do"), "{page}");
        assert!(!page.contains("older"), "{page}");
    }

    #[test]
    fn without_a_compiler_what_rests_on_it_is_not_checked() {
        let (states, page) = checked(|installation, _| installation.compiler = None);
        assert_eq!(states, [Failed, NotChecked, NotChecked, NotChecked, Works, NotChecked]);
        assert!(page.contains("PATH"), "it says where the IDE looked: {page}");
        assert!(page.contains("QB64RUST"), "{page}");
    }

    #[test]
    fn a_compiler_that_does_not_run_says_why() {
        let (states, page) = checked(|_, probes| probes.version = Err("It did not start: denied".into()));
        assert_eq!(states, [Failed, NotChecked, NotChecked, NotChecked, Works, NotChecked]);
        assert!(page.contains("denied"), "{page}");
    }

    #[test]
    fn a_missing_toolchain_is_brought_back_by_an_install() {
        let (states, page) = checked(|_, probes| probes.toolchain = Err("no C++ toolchain found".into()));
        assert_eq!(states, [Works, Failed, Works, NotChecked, Works, NotChecked]);
        assert!(page.contains("The C++ toolchain is missing"), "{page}");
        assert!(page.contains("Installing the IDE again brings it back"), "{page}");
    }

    /// The build fails with this reason.
    fn failing(why: &str) -> smol::channel::Receiver<Result<(), Unbuilt>> {
        let (end, build) = smol::channel::unbounded();
        let advice = "Look there.".into();
        end.try_send(Err(Unbuilt {
            why: why.into(),
            advice,
        }))
        .unwrap();
        build
    }

    #[test]
    fn a_folder_that_cannot_build_is_named_with_its_character() {
        let (states, page) = checked(|_, probes| {
            probes.toolchain = Ok("D:/Tom & Ann/toolchain".into());
            probes.build = failing("not recognized");
        });
        assert_eq!(states, [Works, Works, Works, Works, Works, Failed]);
        assert!(page.contains("`&` in it, as `D:/Tom & Ann/toolchain` has"), "{page}");
        assert!(page.contains("whose path has no `&`"), "{page}");
        assert!(page.contains("not recognized"), "{page}");
        // The compiler's folder counts too, and a build that works is believed.
        let compiler = "C:/Users/José/ide/qb64rust/qb64rust.exe";
        let (_, page) = checked(|installation, probes| {
            installation.compiler = Some(compiler.into());
            probes.build = failing("no");
        });
        assert!(page.contains("whose path has no `é`"), "{page}");
        let (states, _) = checked(|installation, _| installation.compiler = Some(compiler.into()));
        assert_eq!(states, [Works; 6]);
    }

    #[test]
    fn a_server_that_does_not_start_fails_alone() {
        let (states, page) = checked(|_, probes| probes.server = Err("It did not start: gone".into()));
        assert_eq!(states, [Works, Works, Failed, Works, Works, Works]);
        assert!(page.contains("gone"), "{page}");
    }

    #[test]
    fn without_a_debugger_programs_still_run() {
        let why = "no lldb-dap at C:/ide/toolchain/bin/lldb-dap.exe";
        let (states, page) = checked(|_, probes| probes.debugger = Err(why.into()));
        assert_eq!(states, [Works, Works, Works, Failed, Works, Works]);
        assert!(page.contains(why), "{page}");
        assert!(page.contains("Ctrl+F5 runs programs without it"), "{page}");
    }

    /// QB64Rust 0.10.0's own capabilities, as it answered on 2026-12-26.
    #[test]
    fn an_older_compiler_is_named_with_what_does_not_work() {
        let (states, page) = checked(|_, probes| {
            probes.version = Ok("0.10.0".into());
            probes.server = Ok(json!({
                "codeActionProvider": {"resolveProvider": true}, "completionProvider": {}, "definitionProvider": true,
                "documentFormattingProvider": true, "hoverProvider": true, "referencesProvider": true,
                "renameProvider": {"prepareProvider": true}, "signatureHelpProvider": {},
                "workspaceSymbolProvider": true
            }));
        });
        assert_eq!(states, [Works; 6]);
        assert!(page.contains("Version 0.10.0"), "{page}");
        assert!(page.contains(&format!("older than QB64Rust {}", made_for())), "{page}");
        assert!(page.contains("the colors of the code"), "{page}");
        assert!(page.contains("Expand Selection"), "{page}");
        assert!(!page.contains("Rename"), "{page}");
    }

    #[test]
    fn help_that_cannot_be_read_names_what_is_missing() {
        let (states, page) = checked(|installation, _| installation.reference = None);
        assert_eq!(states, [Works, Works, Works, Works, Failed, Works]);
        assert!(page.contains("not found"), "{page}");
        for (gone, what) in [
            ("reference/entries/print.md", "the page of PRINT"),
            ("guide/tutorial/01-first.md", "the tutorial"),
        ] {
            let (states, page) = checked(|installation, _| {
                let root = installation.reference.as_ref().unwrap().ancestors().nth(2).unwrap();
                std::fs::remove_file(root.join(gone)).unwrap();
            });
            assert_eq!(states[4], Failed, "{gone}");
            assert!(page.contains(what), "{page}");
        }
    }

    #[test]
    fn a_failed_build_says_what_to_do() {
        let (states, page) = checked(|_, probes| probes.build = failing("The build failed: no"));
        assert_eq!(states, [Works, Works, Works, Works, Works, Failed]);
        assert!(page.contains("**What to do:** Look there."), "{page}");
    }

    #[test]
    fn the_report_goes_to_a_file_and_the_exit_code_says_whether_all_works() {
        let scratch = Scratch::new();
        let mut installation = installation(&scratch);
        let (probes, end) = StandIns::working();
        let file = scratch.0.join("report.txt");
        end.try_send(Ok(())).unwrap();
        assert_eq!(check_to_file(&installation, &probes, &file), 0);
        let report = std::fs::read_to_string(&file).unwrap();
        for name in [
            "Compiler",
            "C++ toolchain",
            "Language server",
            "Debugger",
            "Help",
            "A small build",
        ] {
            assert!(report.contains(&format!("\n{name}: works\n")), "{report}");
        }
        installation.compiler = None;
        assert_eq!(check_to_file(&installation, &probes, &file), 1);
        assert!(std::fs::read_to_string(&file).unwrap().contains("Compiler: failed"));
    }

    /// A program that runs for half a minute is stopped at its limit.
    #[test]
    fn a_program_past_its_limit_is_stopped() {
        let command = if cfg!(windows) {
            // As a build does, it waits for a program it started.
            let mut command = Command::new("cmd");
            command.args(["/c", "ping -n 30 127.0.0.1"]);
            command
        } else {
            let mut command = Command::new("sleep");
            command.arg("30");
            command
        };
        let started = Instant::now();
        assert!(matches!(run(command, Duration::from_millis(300)), Ok(Ended::Stopped)));
        assert!(started.elapsed() < Duration::from_secs(20));
    }

    #[test]
    fn a_build_that_does_not_start_is_said_and_leaves_no_folder() {
        let built = smol::block_on(SystemProbes.build(Path::new("no-such-qb64rust-here"), None));
        assert!(built.unwrap_err().why.contains("did not start"));
        let left = std::env::temp_dir()
            .join("qb64rust-ide")
            .join(format!("small-build-{}", std::process::id()));
        assert!(!left.exists());
    }

    #[test]
    fn a_path_is_looked_through_for_what_cannot_be_built_with() {
        assert_eq!(unbuildable_in(Path::new(r"C:\Tools (x86)\100%\Jane Doe")), None);
        assert_eq!(unbuildable_in(Path::new(r"C:\a$b&c")), Some('$'));
        assert_eq!(unbuildable_in(Path::new(r"C:\日\ide")), Some('日'));
    }

    #[test]
    fn a_warning_is_not_read_as_the_version() {
        assert_eq!(version_in("qb64rust 0.11.0\n"), "0.11.0");
        assert_eq!(
            version_in("qb64rust 0.11.0\r\nwarning: the settings were not read\r\n"),
            "0.11.0"
        );
        assert_eq!(version_in(""), "");
    }

    /// The installer refuses the same characters.
    #[test]
    fn the_installer_has_the_same_characters() {
        let script = include_str!("../installer/qb64rust-ide.iss");
        assert!(
            script.contains(&format!("#define Unbuildable \"{UNBUILDABLE}\"")),
            "qb64rust-ide.iss names other characters"
        );
    }

    /// The probes of a window whose installation nobody asks about.
    pub fn no_probes() -> Arc<dyn Probes> {
        Arc::new(StandIns::working().0)
    }
}
