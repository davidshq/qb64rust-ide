//! The compiler as the IDE uses it: where `qb64rust` is, how a program is built, and what its output says.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The environment variable that names the compiler to use.
pub const COMPILER_VARIABLE: &str = "QB64RUST";

/// The environment variable that names the folder of the language reference's pages.
pub const REFERENCE_VARIABLE: &str = "QB64RUST_REFERENCE";

/// The executable's name on this system.
fn compiler_name() -> &'static str {
    if cfg!(windows) { "qb64rust.exe" } else { "qb64rust" }
}

/// The environment variable that names the C++ toolchain to `qb64rust`.
pub const TOOLCHAIN_VARIABLE: &str = "QB64RUST_TOOLCHAIN_ROOT";

/// The folder the IDE's executable is in. An install puts the compiler, the reference and the toolchain there.
fn ide_folder() -> Option<PathBuf> {
    std::env::current_exe().ok()?.parent().map(Path::to_path_buf)
}

/// The compiler: the one `QB64RUST` names, else `qb64rust\qb64rust.exe` in the IDE's folder, else the first on
/// `PATH`, else a release build in a checkout of QB64Rust beside this repository, which is where a developer has
/// one.
pub fn find_compiler() -> Option<PathBuf> {
    choose_compiler(
        std::env::var_os(COMPILER_VARIABLE),
        ide_folder().as_deref(),
        std::env::var_os("PATH"),
        sibling("QB64Rust"),
    )
}

/// Where [`find_compiler`] looked and found nothing, for the user.
pub fn where_looked() -> String {
    if let Some(named) = std::env::var_os(COMPILER_VARIABLE) {
        return format!(
            "The variable `{COMPILER_VARIABLE}` names `{}`, and there is no such file.",
            PathBuf::from(named).display()
        );
    }
    let own = ide_folder().unwrap_or_default().join("qb64rust").join(compiler_name());
    format!(
        "No `qb64rust` was found. The IDE looked for `{}`, on PATH, and in a folder `QB64Rust` beside its own.",
        own.display()
    )
}

/// [`find_compiler`]'s order, given the variable, the IDE's folder, `PATH` and a checkout of QB64Rust.
fn choose_compiler(
    named: Option<OsString>,
    ide: Option<&Path>,
    path: Option<OsString>,
    checkout: Option<PathBuf>,
) -> Option<PathBuf> {
    if let Some(named) = named {
        let named = PathBuf::from(named);
        return named.is_file().then_some(named);
    }
    let installed = ide
        .map(|folder| folder.join("qb64rust").join(compiler_name()))
        .filter(|p| p.is_file());
    let on_path = || {
        path.and_then(|path| {
            std::env::split_paths(&path)
                .map(|folder| folder.join(compiler_name()))
                .find(|p| p.is_file())
        })
    };
    installed.or_else(on_path).or_else(|| {
        let beside = checkout?.join("target").join("release").join(compiler_name());
        beside.is_file().then_some(beside)
    })
}

/// The folder of the reference's pages, one Markdown file per word: the one `QB64RUST_REFERENCE` names, else
/// `reference\entries` in the IDE's folder, else `docs\reference\entries` in a checkout of QB64Rust beside this
/// repository.
pub fn find_reference() -> Option<PathBuf> {
    choose_reference(
        std::env::var_os(REFERENCE_VARIABLE),
        ide_folder().as_deref(),
        sibling("QB64Rust"),
    )
}

/// [`find_reference`]'s order, given the variable, the IDE's folder and a checkout of QB64Rust.
fn choose_reference(named: Option<OsString>, ide: Option<&Path>, checkout: Option<PathBuf>) -> Option<PathBuf> {
    if let Some(named) = named {
        let named = PathBuf::from(named);
        return named.is_dir().then_some(named);
    }
    let installed = ide
        .map(|folder| folder.join("reference").join("entries"))
        .filter(|p| p.is_dir());
    installed.or_else(|| {
        let folder = checkout?.join("docs").join("reference").join("entries");
        folder.is_dir().then_some(folder)
    })
}

/// The toolchain to give `compiler`: the IDE's folder's `toolchain`, when it exists, `compiler` is the IDE's own
/// (`qb64rust\qb64rust.exe` in that folder), and the user has not set `QB64RUST_TOOLCHAIN_ROOT`. Otherwise none, and
/// the compiler finds its own: another compiler, such as a developer's build named by `QB64RUST`, may want another.
pub fn find_toolchain(compiler: Option<&Path>) -> Option<PathBuf> {
    let user_set = std::env::var_os(TOOLCHAIN_VARIABLE).is_some_and(|v| !v.is_empty());
    choose_toolchain(user_set, ide_folder().as_deref(), compiler)
}

/// [`find_toolchain`]'s rule, given whether the user set the variable, the IDE's folder and the compiler chosen.
fn choose_toolchain(user_set: bool, ide: Option<&Path>, compiler: Option<&Path>) -> Option<PathBuf> {
    let ide = ide?;
    if user_set || compiler != Some(ide.join("qb64rust").join(compiler_name()).as_path()) {
        return None;
    }
    Some(ide.join("toolchain")).filter(|p| p.is_dir())
}

/// A folder beside this repository, found from the folder the IDE was started in or from the executable.
fn sibling(name: &str) -> Option<PathBuf> {
    let starts = [std::env::current_dir().ok(), std::env::current_exe().ok()];
    starts.into_iter().flatten().find_map(|start| {
        start
            .ancestors()
            .skip(1)
            .map(|above| above.join(name))
            .find(|candidate| candidate.is_dir())
    })
}

/// On Windows, keeps a child process from opening a console window of its own. Elsewhere it does nothing.
pub fn no_console_window(command: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        /// `CREATE_NO_WINDOW` of the Windows API.
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(not(windows))]
    let _ = command;
}

/// The executable a build of `source` writes: beside it, with the system's ending.
pub fn executable_for(source: &Path) -> PathBuf {
    source.with_extension(if cfg!(windows) { "exe" } else { "" })
}

/// How bad a message is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    /// The program does not build.
    Error,
    /// The program builds.
    Warning,
}

/// One message of the compiler.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    /// The file as the compiler printed it.
    pub file: String,
    /// The line, counted from 1.
    pub line: u32,
    /// The column, counted from 1.
    pub column: u32,
    /// Error or warning.
    pub severity: Severity,
    /// The text, with the text of the notes that follow it.
    pub text: String,
}

/// One line of the form `file:line:column: kind: text`, as (file, line, column, kind, text). The file may hold a
/// drive's colon, so the line and the column are the last two numbers before the kind.
fn diagnostic_line(line: &str) -> Option<(&str, u32, u32, &str, &str)> {
    for kind in ["error", "warning", "note"] {
        let mark = format!(": {kind}: ");
        let Some(at) = line.find(&mark) else { continue };
        let (place, text) = (&line[..at], &line[at + mark.len()..]);
        let mut parts = place.rsplitn(3, ':');
        let column = parts.next()?.parse().ok()?;
        let row = parts.next()?.parse().ok()?;
        return Some((parts.next()?, row, column, kind, text));
    }
    None
}

/// The messages in a build's output. A note is added to the message before it. A build that failed without a
/// message (the C++ build failed, or the compiler stopped) gives one error on line 1 with the output's last lines.
pub fn parse_output(output: &str, succeeded: bool) -> Vec<Message> {
    let mut messages: Vec<Message> = Vec::new();
    for line in output.lines() {
        let Some((file, row, column, kind, text)) = diagnostic_line(line.trim_end()) else {
            continue;
        };
        if kind == "note" {
            if let Some(last) = messages.last_mut() {
                last.text.push('\n');
                last.text.push_str(text);
            }
            continue;
        }
        let severity = if kind == "error" {
            Severity::Error
        } else {
            Severity::Warning
        };
        messages.push(Message {
            file: file.to_string(),
            line: row,
            column,
            severity,
            text: text.to_string(),
        });
    }
    if !succeeded && !messages.iter().any(|m| m.severity == Severity::Error) {
        let lines: Vec<&str> = output.lines().map(str::trim_end).filter(|l| !l.is_empty()).collect();
        let tail = lines[lines.len().saturating_sub(3)..].join("\n");
        let text = format!("The build failed.\n{tail}");
        messages.push(Message {
            file: String::new(),
            line: 1,
            column: 1,
            severity: Severity::Error,
            text,
        });
    }
    messages
}

/// What a build gave.
#[derive(Debug, Clone)]
pub struct Built {
    /// The executable, when the build succeeded.
    pub executable: Option<PathBuf>,
    /// The compiler's messages.
    pub messages: Vec<Message>,
    /// Everything the compiler printed, its standard output then its standard error, for the Output tab.
    pub output: String,
}

/// The command that builds `source` with `compiler`, given `toolchain` as `QB64RUST_TOOLCHAIN_ROOT` when there is
/// one. With `debug` the debugger can show the program in BASIC's terms.
pub fn build_command(compiler: &Path, toolchain: Option<&Path>, source: &Path, debug: bool) -> Command {
    let mut command = Command::new(compiler);
    if debug {
        command.arg("--debug");
    }
    command.arg(source).arg("-o").arg(executable_for(source));
    if let Some(folder) = source.parent() {
        command.current_dir(folder);
    }
    if let Some(toolchain) = toolchain {
        command.env(TOOLCHAIN_VARIABLE, toolchain);
    }
    no_console_window(&mut command);
    command
}

/// The command that checks `source` with `compiler`, with the warnings about likely mistakes. It writes the program's
/// C++, though it compiles none, so that goes into `folder` and not beside the program.
fn check_command(compiler: &Path, source: &Path, folder: &Path) -> Command {
    let mut command = Command::new(compiler);
    command.args(["-z", "-w"]).arg(source);
    command
        .arg("-o")
        .arg(folder.join(executable_for(Path::new("check.bas"))));
    if let Some(folder) = source.parent() {
        command.current_dir(folder);
    }
    no_console_window(&mut command);
    command
}

/// Checks `source` with `compiler` without building it, and waits for it, as [`build`] does. `folder` is one of its own
/// for what the compiler writes; it is removed afterwards.
pub fn check(compiler: &Path, source: &Path, folder: &Path) -> Built {
    let checked = match std::fs::create_dir_all(folder) {
        Ok(()) => run_compiler(check_command(compiler, source, folder), executable_for(source)),
        Err(error) => not_started(&error),
    };
    let _ = std::fs::remove_dir_all(folder);
    Built {
        executable: None,
        ..checked
    }
}

/// Builds `source` with `compiler`, and `toolchain` if given, and waits for it. This blocks, so it runs off the
/// window's thread. `debug` is as for [`build_command`].
pub fn build(compiler: &Path, toolchain: Option<&Path>, source: &Path, debug: bool) -> Built {
    let command = build_command(compiler, toolchain, source, debug);
    run_compiler(command, executable_for(source))
}

/// What a compiler that did not start gives.
fn not_started(error: &std::io::Error) -> Built {
    let text = format!("The compiler did not start: {error}");
    let message = Message {
        file: String::new(),
        line: 1,
        column: 1,
        severity: Severity::Error,
        text: text.clone(),
    };
    Built {
        executable: None,
        messages: vec![message],
        output: text,
    }
}

/// Runs the compiler's `command`, which gives `executable` when it succeeds.
fn run_compiler(mut command: Command, executable: PathBuf) -> Built {
    match command.output() {
        Ok(output) => {
            let text = [
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr),
            ]
            .concat();
            let succeeded = output.status.success();
            Built {
                executable: succeeded.then_some(executable),
                messages: parse_output(&text, succeeded),
                output: text,
            }
        }
        Err(error) => not_started(&error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn errors_warnings_and_notes_are_read() {
        let output = "C:\\games\\a.bas:2:6: error: expected `)`\n\
                      a.bas:2:1: note: the `(` is here\n\
                      lib.bm:10:3: warning: `x` is used once\n\
                      1 error, 1 warning\n";
        let messages = parse_output(output, false);
        assert_eq!(messages.len(), 2);
        assert_eq!(messages[0].file, "C:\\games\\a.bas");
        assert_eq!((messages[0].line, messages[0].column), (2, 6));
        assert_eq!(messages[0].severity, Severity::Error);
        assert_eq!(messages[0].text, "expected `)`\nthe `(` is here");
        assert_eq!(messages[1].severity, Severity::Warning);
        assert_eq!(messages[1].file, "lib.bm");
    }

    #[test]
    fn a_failure_without_a_message_gives_one_error() {
        let messages = parse_output("linking\nundefined symbol: main\n\nclang: error\n", false);
        assert_eq!(messages.len(), 1);
        assert_eq!(messages[0].line, 1);
        assert_eq!(
            messages[0].text,
            "The build failed.\nlinking\nundefined symbol: main\nclang: error"
        );
    }

    /// A compiler that does not start gives one error, and its reason is the build's output too.
    #[test]
    fn a_compiler_that_does_not_start_gives_its_reason_as_the_output() {
        let built = build(Path::new("no-such-qb64rust-here"), None, Path::new("a.bas"), false);
        assert!(built.executable.is_none());
        assert_eq!(built.messages.len(), 1);
        assert!(
            built.output.starts_with("The compiler did not start"),
            "output: {}",
            built.output
        );
        assert_eq!(built.messages[0].text, built.output);
    }

    /// A check names the compiler's option for it, writes nothing beside the program, and leaves no folder.
    #[test]
    fn a_check_writes_elsewhere_and_cleans_up() {
        let folder = scratch("check").join("work");
        let command = check_command(Path::new("qb64rust"), Path::new("games/a.bas"), &folder);
        let args: Vec<_> = command.get_args().map(|a| a.to_string_lossy().into_owned()).collect();
        assert_eq!(args[..4], ["-z", "-w", "games/a.bas", "-o"]);
        assert!(Path::new(&args[4]).starts_with(&folder), "{args:?}");
        let checked = check(Path::new("no-such-qb64rust-here"), Path::new("a.bas"), &folder);
        assert_eq!(checked.messages.len(), 1);
        assert!(!folder.exists());
    }

    #[test]
    fn a_clean_build_gives_no_message() {
        assert!(parse_output("", true).is_empty());
    }

    #[test]
    fn the_executable_is_beside_the_source() {
        let exe = executable_for(Path::new("games/a.bas"));
        assert_eq!(exe, Path::new(if cfg!(windows) { "games/a.exe" } else { "games/a" }));
    }

    /// A fresh empty folder under the system's temporary folder, named for the test.
    fn scratch(name: &str) -> PathBuf {
        let folder = std::env::temp_dir()
            .join("qb64rust-ide-tests")
            .join(format!("{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    /// Writes an empty file at `path`, making its folders, and returns the path.
    fn touch(path: PathBuf) -> PathBuf {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, b"").unwrap();
        path
    }

    /// An installed IDE's own compiler comes before one on `PATH`.
    #[test]
    fn the_ide_folders_compiler_wins_over_path() {
        let root = scratch("compiler-folder");
        let ide = root.join("ide");
        let installed = touch(ide.join("qb64rust").join(compiler_name()));
        let elsewhere = root.join("bin");
        touch(elsewhere.join(compiler_name()));
        let path = std::env::join_paths([&elsewhere]).unwrap();
        assert_eq!(choose_compiler(None, Some(&ide), Some(path), None), Some(installed));
    }

    /// With nothing in the IDE's folder, `PATH` is looked at.
    #[test]
    fn path_is_used_when_the_ide_folder_has_no_compiler() {
        let root = scratch("compiler-path");
        let on_path = touch(root.join("bin").join(compiler_name()));
        let path = std::env::join_paths([root.join("bin")]).unwrap();
        assert_eq!(
            choose_compiler(None, Some(&root.join("ide")), Some(path), None),
            Some(on_path)
        );
    }

    /// `QB64RUST` comes before the IDE's own compiler.
    #[test]
    fn the_variable_wins_over_the_ide_folder() {
        let root = scratch("compiler-variable");
        let ide = root.join("ide");
        touch(ide.join("qb64rust").join(compiler_name()));
        let named = touch(root.join("mine").join(compiler_name()));
        let chosen = choose_compiler(Some(named.clone().into_os_string()), Some(&ide), None, None);
        assert_eq!(chosen, Some(named));
    }

    /// The reference's pages are read from the IDE's folder before a checkout's, and the variable comes first.
    #[test]
    fn the_reference_is_read_from_the_ide_folder() {
        let root = scratch("reference");
        let ide = root.join("ide");
        let installed = ide.join("reference").join("entries");
        touch(installed.join("print.md"));
        let checkout = root.join("QB64Rust");
        touch(checkout.join("docs").join("reference").join("entries").join("print.md"));
        assert_eq!(
            choose_reference(None, Some(&ide), Some(checkout.clone())),
            Some(installed)
        );
        let mine = root.join("pages");
        std::fs::create_dir_all(&mine).unwrap();
        let named = choose_reference(Some(mine.clone().into_os_string()), Some(&ide), Some(checkout));
        assert_eq!(named, Some(mine));
    }

    /// A `toolchain` folder beside the IDE is given to the IDE's own compiler, unless the user set the variable, and
    /// never to another compiler.
    #[test]
    fn a_toolchain_beside_the_ide_is_given_to_its_own_compiler_only() {
        let root = scratch("toolchain");
        let own = root.join("qb64rust").join(compiler_name());
        assert_eq!(choose_toolchain(false, Some(&root), Some(&own)), None);
        std::fs::create_dir_all(root.join("toolchain")).unwrap();
        assert_eq!(
            choose_toolchain(false, Some(&root), Some(&own)),
            Some(root.join("toolchain"))
        );
        assert_eq!(choose_toolchain(true, Some(&root), Some(&own)), None);
        let other = root.join("dev").join(compiler_name());
        assert_eq!(choose_toolchain(false, Some(&root), Some(&other)), None);
        assert_eq!(choose_toolchain(false, Some(&root), None), None);
    }

    /// The build's command carries the toolchain as `QB64RUST_TOOLCHAIN_ROOT`, and carries no such variable without
    /// one, so the user's own setting reaches the compiler as it is.
    #[test]
    fn the_build_command_sets_the_toolchain_variable_only_when_given() {
        let source = Path::new("games/a.bas");
        let toolchain = Path::new("C:/ide/toolchain");
        let with = build_command(Path::new("qb64rust"), Some(toolchain), source, false);
        let set: Vec<_> = with.get_envs().filter(|(k, _)| *k == TOOLCHAIN_VARIABLE).collect();
        assert_eq!(
            set,
            [(std::ffi::OsStr::new(TOOLCHAIN_VARIABLE), Some(toolchain.as_os_str()))]
        );
        let without = build_command(Path::new("qb64rust"), None, source, true);
        assert_eq!(without.get_args().next(), Some("--debug".as_ref()));
        assert_eq!(without.get_envs().filter(|(k, _)| *k == TOOLCHAIN_VARIABLE).count(), 0);
    }
}
