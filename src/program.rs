//! A started program: in a window of its own, or with its console's text and input over pipes, for the Output tab (design
//! D3 to D5 of the OpenSpec change `run-commands`). Nothing here knows about the window.

use std::io::{Read, Write as _};
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc::{Receiver, Sender, SyncSender, TryRecvError, channel, sync_channel};

use crate::dap_client::RunCommand;
use crate::files::{Encoding, choose_encoding, decode};

/// The most text of a program that is kept. When there is more, the oldest lines go.
const MOST_TEXT: usize = 1_000_000;

/// The most bytes taken from a program at once, so that one that prints without end leaves time to draw.
const MOST_AT_ONCE: usize = 256 * 1024;

/// Where a built program writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Its own window only.
    Window,
    /// A console.
    Console,
    /// The executable does not say, as on Linux and macOS.
    Unknown,
}

/// Reads from an executable whether it is a console program. On Windows the system itself reads it there, to give the
/// program a console or not.
pub fn kind_of(exe: &Path) -> Kind {
    /// The subsystem in the header of a Windows executable; `None` for any other file.
    fn subsystem(exe: &Path) -> Option<u16> {
        let mut start = Vec::new();
        std::fs::File::open(exe).ok()?.take(4096).read_to_end(&mut start).ok()?;
        let place = start.get(0x3C..0x40)?;
        let header = usize::try_from(u32::from_le_bytes(place.try_into().ok()?)).ok()?;
        if start.get(header..header + 4)? != b"PE\0\0" {
            return None;
        }
        // After the signature (4 bytes) and the file header (20); its place is the same for 32 and 64 bits.
        let at = header + 24 + 68;
        Some(u16::from_le_bytes(start.get(at..at + 2)?.try_into().ok()?))
    }
    match subsystem(exe) {
        Some(3) => Kind::Console,
        Some(_) => Kind::Window,
        None => Kind::Unknown,
    }
}

/// Gives `command` the command line the user typed. On Windows a program reads its command line itself, so it gets the
/// text as it is, as from a console.
#[cfg(windows)]
fn give_arguments(command: &mut Command, typed: &str) {
    use std::os::windows::process::CommandExt as _;
    if !typed.trim().is_empty() {
        command.raw_arg(typed.trim());
    }
}

/// Gives `command` the command line the user typed.
#[cfg(not(windows))]
fn give_arguments(command: &mut Command, typed: &str) {
    command.args(words(typed));
}

/// The words of the command line the user typed, as a program finds them on Windows: by the system's own function. The
/// debugger gives a program words, and puts the quotes around them itself (task 1.3 of the OpenSpec change `debugger`).
#[cfg(windows)]
pub fn words(typed: &str) -> Vec<String> {
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::UI::Shell::CommandLineToArgvW;
    // The first word is the program's name, which the function reads by another rule.
    let line: Vec<u16> = "x "
        .encode_utf16()
        .chain(typed.trim().encode_utf16())
        .chain([0])
        .collect();
    let mut count = 0;
    // SAFETY: the line ends in 0. The answer is null or an array of `count` texts that end in 0, freed once after its
    // last use.
    unsafe {
        let found = CommandLineToArgvW(line.as_ptr(), &raw mut count);
        if found.is_null() {
            return Vec::new();
        }
        let words = (1..usize::try_from(count).unwrap_or(0)).map(|ix| {
            let text = *found.add(ix);
            let length = (0..).take_while(|at| *text.add(*at) != 0).count();
            String::from_utf16_lossy(std::slice::from_raw_parts(text, length))
        });
        let words = words.collect();
        LocalFree(found.cast());
        words
    }
}

/// The words of the command line the user typed, split at its blanks but for those inside quotes.
#[cfg(not(windows))]
pub fn words(typed: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut argument: Option<String> = None;
    let mut quote = None;
    for c in typed.chars() {
        match quote {
            Some(open) if c == open => quote = None,
            None if c == '"' || c == '\'' => {
                quote = Some(c);
                argument.get_or_insert_default();
            }
            None if c.is_whitespace() => {
                words.extend(argument.take());
            }
            _ => argument.get_or_insert_default().push(c),
        }
    }
    words.extend(argument);
    words
}

/// Where a started program's console is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Console {
    /// Its text and input go over pipes, and no window opens for them.
    Piped,
    /// In a window of its own, which Windows opens for a console program.
    Own,
    /// Nowhere.
    None,
}

/// The two ends of a program's console.
struct Pipes {
    output: Receiver<Vec<u8>>,
    input: Sender<Vec<u8>>,
}

/// A started program.
pub struct Program {
    child: Child,
    /// Its console's text and input; `None` for a program in a window of its own.
    pipes: Option<Pipes>,
    /// Whether it goes on when nothing here holds it any more.
    stays: bool,
}

impl Program {
    /// Starts `exe` in its own folder with the command line `arguments`. With `piped`, no console window opens, and its
    /// text and input go through this.
    pub fn start(exe: &Path, arguments: &str, piped: bool) -> std::io::Result<Self> {
        let mut command = Command::new(exe);
        if let Some(folder) = exe.parent().filter(|folder| !folder.as_os_str().is_empty()) {
            command.current_dir(folder);
        }
        give_arguments(&mut command, arguments);
        let console = if piped { Console::Piped } else { Console::Own };
        Self::spawn(command, console, !piped)
    }

    /// Runs the command that the debugger wants run and that becomes the program.
    pub fn run(run: &RunCommand, console: Console) -> std::io::Result<Self> {
        let Some((program, arguments)) = run.args.split_first() else {
            return Err(std::io::Error::other("the debugger named no command"));
        };
        let mut command = Command::new(program);
        command.args(arguments);
        if let Some(folder) = &run.folder {
            command.current_dir(folder);
        }
        for (name, value) in &run.variables {
            match value {
                Some(value) => command.env(name, value),
                None => command.env_remove(name),
            };
        }
        Self::spawn(command, console, false)
    }

    /// Starts `command`, which is the program or becomes it.
    fn spawn(mut command: Command, console: Console, stays: bool) -> std::io::Result<Self> {
        match console {
            Console::Piped => {
                crate::compiler::no_console_window(&mut command);
                command
                    .stdin(Stdio::piped())
                    .stdout(Stdio::piped())
                    .stderr(Stdio::piped());
            }
            Console::Own => own_console(&mut command),
            Console::None => crate::compiler::no_console_window(&mut command),
        }
        let mut child = command.spawn()?;
        let pipes = (console == Console::Piped).then(|| {
            // A bounded channel: a program that prints faster than it is shown waits, as at a console.
            let (text, output) = sync_channel(16);
            if let Some(out) = child.stdout.take() {
                let text = text.clone();
                std::thread::spawn(move || pass_on(out, &text));
            }
            if let Some(errors) = child.stderr.take() {
                std::thread::spawn(move || pass_on(errors, &text));
            }
            let (input, lines) = channel::<Vec<u8>>();
            if let Some(mut stdin) = child.stdin.take() {
                // A program that does not read lets its pipe fill up, and the write then waits here.
                std::thread::spawn(move || {
                    while let Ok(line) = lines.recv() {
                        if stdin.write_all(&line).and_then(|()| stdin.flush()).is_err() {
                            break;
                        }
                    }
                });
            }
            Pipes { output, input }
        });
        Ok(Self { child, pipes, stays })
    }

    /// The number of its process.
    pub fn number(&self) -> u32 {
        self.child.id()
    }

    /// What it has printed since the last time, and whether more can come. It does not wait.
    pub fn read(&self) -> (Vec<u8>, bool) {
        let mut bytes = Vec::new();
        let Some(pipes) = &self.pipes else {
            return (bytes, false);
        };
        while bytes.len() < MOST_AT_ONCE {
            match pipes.output.try_recv() {
                Ok(more) => bytes.extend(more),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return (bytes, false),
            }
        }
        (bytes, true)
    }

    /// Types `bytes` at its console.
    pub fn send(&self, bytes: Vec<u8>) {
        if let Some(pipes) = &self.pipes {
            // It fails only when the program has ended, which is seen on its own.
            let _ = pipes.input.send(bytes);
        }
    }

    /// How it ended, or `None` while it runs.
    pub fn ended(&mut self) -> Option<std::io::Result<ExitStatus>> {
        self.child.try_wait().transpose()
    }

    /// Ends it now, and waits until it is gone, so that its executable can be written again.
    pub fn stop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Drop for Program {
    /// A program with a window of its own goes on without the IDE. One whose console was here has nothing to show itself
    /// in, and one that was debugged could be stopped for ever, so these end.
    fn drop(&mut self) {
        if !self.stays {
            self.stop();
        }
    }
}

/// On Windows, opens a console of its own for a console program, also when the IDE has one, as a debug build does.
fn own_console(command: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        /// `CREATE_NEW_CONSOLE` of the Windows API.
        const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;
        command.creation_flags(CREATE_NEW_CONSOLE);
    }
    #[cfg(not(windows))]
    let _ = command;
}

/// Passes what a program prints on, piece by piece, until it ends or nobody listens.
fn pass_on(mut from: impl Read, to: &SyncSender<Vec<u8>>) {
    let mut piece = [0; 8192];
    while let Ok(count) = from.read(&mut piece) {
        if count == 0 || to.send(piece[..count].to_vec()).is_err() {
            break;
        }
    }
}

/// The text of a program's console, made from its bytes.
#[derive(Default)]
pub struct ConsoleText {
    /// The text so far, its last line as far as it has come.
    text: String,
    /// Where that last line starts in `text`.
    last_line: usize,
    /// The bytes of that last line.
    open: Vec<u8>,
}

impl ConsoleText {
    /// The text so far.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Adds what the program printed. `CLS` clears the text: on a pipe it prints a form feed.
    ///
    /// Each line is read as UTF-8 when it is that, else as code page 437, so nobody has to say which strings the program
    /// has.
    pub fn add(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            match byte {
                0x0C => {
                    self.text.clear();
                    self.open.clear();
                    self.last_line = 0;
                }
                b'\n' => {
                    self.show_open(true);
                    self.text.push('\n');
                    self.last_line = self.text.len();
                    self.open.clear();
                }
                // The bell.
                0x07 => {}
                _ => self.open.push(byte),
            }
        }
        self.show_open(false);
        if self.text.len() > MOST_TEXT {
            // A quarter goes at once, so that this does not come with every line.
            let from = self.text.ceil_char_boundary(self.text.len() - MOST_TEXT / 4 * 3);
            // A line longer than all that is cut where it is.
            let from = self.text[from..self.last_line.max(from)]
                .find('\n')
                .map_or(from, |end| from + end + 1);
            self.text.drain(..from);
            if from > self.last_line {
                // The open line itself was cut: what is left of it counts as shown.
                self.open.clear();
                self.last_line = self.text.len();
            } else {
                self.last_line -= from;
            }
        }
    }

    /// Puts the open line in the text in the place of what was there of it.
    fn show_open(&mut self, whole: bool) {
        self.text.truncate(self.last_line);
        let mut bytes = self.open.as_slice();
        if whole {
            bytes = bytes.strip_suffix(b"\r").unwrap_or(bytes);
        }
        // The end of an unfinished line can be a character still on its way.
        let start = match std::str::from_utf8(bytes) {
            Err(error) if !whole && error.error_len().is_none() && error.valid_up_to() > 0 => {
                &bytes[..error.valid_up_to()]
            }
            _ => bytes,
        };
        let encoding = choose_encoding(start, None);
        // Text after a `\r` alone is written over the line from its start, as a counter does.
        let mut line: Vec<char> = Vec::new();
        for part in start.split(|byte| *byte == b'\r') {
            let part: Vec<char> = decode(part, encoding).0.chars().collect();
            if part.len() >= line.len() {
                line = part;
            } else {
                line.splice(..part.len(), part);
            }
        }
        self.text.extend(line);
    }
}

/// The bytes of a line typed at a program's console, with the line end that the system's console gives. `None` when the
/// program's strings do not hold one of its characters.
pub fn typed_line(line: &str, encoding: Encoding) -> Option<Vec<u8>> {
    let format = crate::files::Format {
        encoding,
        ..Default::default()
    };
    crate::files::encode(&format!("{line}\n"), format).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    /// The text after these pieces.
    fn shown(pieces: &[&[u8]]) -> String {
        let mut console = ConsoleText::default();
        for piece in pieces {
            console.add(piece);
        }
        console.text().to_string()
    }

    #[test]
    fn lines_lose_their_cr_and_an_open_line_is_shown() {
        assert_eq!(shown(&[b" 1 \r\n 2 \r", b"\nName? "]), " 1 \n 2 \nName? ");
    }

    #[test]
    fn each_line_is_read_in_its_encoding() {
        assert_eq!(shown(&[b"\xC4\xC4\r\n", "é日\r\n".as_bytes()]), "──\né日\n");
        // A character that comes in two pieces is not shown as two others in between.
        let mut console = ConsoleText::default();
        console.add(b"a\xE6\x97");
        assert_eq!(console.text(), "a");
        console.add(b"\xA5");
        assert_eq!(console.text(), "a日");
    }

    #[test]
    fn cls_clears_and_a_counter_stays_in_its_line() {
        assert_eq!(shown(&[b"old\r\n\x0Cnew"]), "new");
        assert_eq!(shown(&[b"100%\r99%", b"\r5"]), "59%%");
    }

    #[test]
    fn the_oldest_lines_go() {
        let mut console = ConsoleText::default();
        for n in 0..200_000 {
            console.add(format!("line {n}\r\n").as_bytes());
        }
        assert!(console.text().len() <= MOST_TEXT);
        assert!(console.text().starts_with("line "), "it starts with a whole line");
        assert!(console.text().ends_with("line 199999\n"));
        // One line without an end does not grow for ever either.
        console.add(&vec![b'x'; MOST_TEXT + 10]);
        console.add(b"y\r\nnext");
        assert!(console.text().len() <= MOST_TEXT);
        assert!(console.text().ends_with("next"));
    }

    #[test]
    fn a_typed_line_has_the_programs_encoding() {
        let end: &[u8] = if cfg!(windows) { b"\r\n" } else { b"\n" };
        assert_eq!(typed_line("é", Encoding::Cp437), Some([b"\x82", end].concat()));
        assert_eq!(typed_line("é", Encoding::Utf8), Some(["é".as_bytes(), end].concat()));
        assert_eq!(typed_line("日", Encoding::Cp437), None);
    }

    #[test]
    fn a_command_line_is_cut_into_words() {
        assert_eq!(words("  /level 3 "), ["/level", "3"]);
        assert_eq!(words("\"a b\" c  \"\""), ["a b", "c", ""]);
        assert!(words("").is_empty());
        #[cfg(windows)]
        assert_eq!(words(r#"a\"b "C:\my dir\\" z"#), ["a\"b", r"C:\my dir\", "z"]);
    }

    /// A program of the system that reads commands from its console.
    fn shell() -> std::path::PathBuf {
        if cfg!(windows) {
            std::env::var_os("ComSpec").expect("ComSpec is set").into()
        } else {
            "/bin/sh".into()
        }
    }

    #[test]
    fn a_program_answers_what_is_typed_and_gives_its_exit_code() {
        let mut program = Program::start(&shell(), "", true).unwrap();
        for line in ["echo hello", "exit 3"] {
            program.send(typed_line(line, Encoding::Cp437).unwrap());
        }
        let started = Instant::now();
        let mut console = ConsoleText::default();
        loop {
            let (bytes, more) = program.read();
            console.add(&bytes);
            if !more {
                break;
            }
            assert!(started.elapsed() < Duration::from_secs(20), "{}", console.text());
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(console.text().lines().any(|line| line == "hello"), "{}", console.text());
        let status = program.child.wait().unwrap();
        assert_eq!(status.code(), Some(3));
    }

    #[test]
    fn a_program_that_waits_can_be_stopped() {
        let mut program = Program::start(&shell(), "", true).unwrap();
        assert!(program.ended().is_none());
        program.stop();
        assert!(program.ended().is_some());
    }

    #[cfg(windows)]
    #[test]
    fn the_executable_says_whether_it_has_a_console() {
        assert_eq!(kind_of(&shell()), Kind::Console);
        let folder = std::path::PathBuf::from(std::env::var_os("WINDIR").expect("WINDIR is set"));
        assert_eq!(kind_of(&folder.join("explorer.exe")), Kind::Window);
        assert_eq!(kind_of(&folder.join("win.ini")), Kind::Unknown);
    }
}
