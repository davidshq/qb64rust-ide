//! The compiler as the IDE uses it: where `qb64rust` is, how a program is built, and what its output says.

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

/// The compiler: the one `QB64RUST` names, else the first on `PATH`, else a release build in a checkout of
/// QB64Rust beside this repository, which is where a developer has one.
pub fn find_compiler() -> Option<PathBuf> {
    if let Some(named) = std::env::var_os(COMPILER_VARIABLE) {
        let named = PathBuf::from(named);
        return named.is_file().then_some(named);
    }
    let on_path = std::env::var_os("PATH").and_then(|path| {
        std::env::split_paths(&path)
            .map(|folder| folder.join(compiler_name()))
            .find(|p| p.is_file())
    });
    on_path.or_else(|| {
        let beside = sibling("QB64Rust")?
            .join("target")
            .join("release")
            .join(compiler_name());
        beside.is_file().then_some(beside)
    })
}

/// The folder of the reference's pages, one Markdown file per word: the one `QB64RUST_REFERENCE` names, else
/// `docs\reference\entries` in a checkout of QB64Rust beside this repository.
pub fn find_reference() -> Option<PathBuf> {
    let folder = match std::env::var_os(REFERENCE_VARIABLE) {
        Some(named) => PathBuf::from(named),
        None => sibling("QB64Rust")?.join("docs").join("reference").join("entries"),
    };
    folder.is_dir().then_some(folder)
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

/// Builds `source` with `compiler` and waits for it. This blocks, so it runs off the window's thread.
pub fn build(compiler: &Path, source: &Path) -> Built {
    let executable = executable_for(source);
    let mut command = Command::new(compiler);
    command.arg(source).arg("-o").arg(&executable);
    if let Some(folder) = source.parent() {
        command.current_dir(folder);
    }
    no_console_window(&mut command);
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
        Err(error) => {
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
    }
}

/// Starts a built program in its own folder and returns it without waiting.
pub fn run(executable: &Path) -> std::io::Result<std::process::Child> {
    let mut command = Command::new(executable);
    if let Some(folder) = executable.parent() {
        command.current_dir(folder);
    }
    command.spawn()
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
        let built = build(Path::new("no-such-qb64rust-here"), Path::new("a.bas"));
        assert!(built.executable.is_none());
        assert_eq!(built.messages.len(), 1);
        assert!(
            built.output.starts_with("The compiler did not start"),
            "output: {}",
            built.output
        );
        assert_eq!(built.messages[0].text, built.output);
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
}
