//! Files that Windows hands to the IDE: what the command line says, and how a second IDE passes its files to the one
//! that runs (design D6 of the OpenSpec change `windows-installer`). Nothing here knows about the window.
//!
//! The files go through the folder `open\` of the IDE's data:
//!
//! ```text
//! open\starting        held by an IDE from its look for others until it holds a session of its own
//! open\<name>.json     a request: the full paths of the files to open
//! open\<name>.mine     there while somebody ends that request
//! ```
//!
//! A running IDE claims a request, or its sender takes it back, by making the file `.mine`. The system lets only one make
//! it. That one then removes the request, and `.mine` after it. A rename would not do: on Windows two programs can both
//! rename one file, since the second rename follows the file to its new name.

use std::ffi::OsString;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use smol::channel::{Receiver, unbounded};

use crate::files::write_whole;

/// How often a running IDE looks for requests.
const LOOK: Duration = Duration::from_millis(250);

/// How long a second IDE waits for its request to be claimed.
pub const PATIENCE: Duration = Duration::from_secs(3);

/// A request this old was left by an IDE that ended before it could take it back.
const OLD: Duration = Duration::from_secs(30);

/// What the command line asks for.
#[derive(Debug, PartialEq, Eq)]
pub enum Asked {
    /// The window, with these files open.
    Window(Vec<PathBuf>),
    /// The report of the installation, written to this file, with no window.
    Check(PathBuf),
}

/// Reads the command line, without the program's own name. `--check` with no file after it is an error.
pub fn read_arguments(arguments: impl IntoIterator<Item = OsString>) -> Result<Asked, String> {
    let mut arguments = arguments.into_iter();
    let mut files = Vec::new();
    while let Some(argument) = arguments.next() {
        if argument == "--check" {
            let file = arguments
                .next()
                .ok_or("--check needs the name of a file for its report")?;
            return Ok(Asked::Check(file.into()));
        }
        // A running IDE has another current folder.
        let path = PathBuf::from(argument);
        files.push(std::path::absolute(&path).unwrap_or(path));
    }
    Ok(Asked::Window(files))
}

/// The folder of the requests.
fn folder(data: &Path) -> PathBuf {
    data.join("open")
}

/// Waits until no other IDE is between its look for others and its session, and keeps others from it while the file
/// given back lives. `None` when the folder cannot be written; the IDE then starts without it.
pub fn starting(data: &Path) -> Option<File> {
    let folder = folder(data);
    std::fs::create_dir_all(&folder).ok()?;
    let file = File::options()
        .create(true)
        .write(true)
        .truncate(false)
        .open(folder.join("starting"))
        .ok()?;
    file.lock().ok()?;
    Some(file)
}

/// Asks the running IDE to open `files`, and waits up to `patience`. Whether it took them; if not, it never will.
pub fn hand_over(data: &Path, files: &[PathBuf], patience: Duration) -> bool {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    let since = since.unwrap_or_default().as_millis();
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let name = format!("{since}-{}-{n}", std::process::id());
    let request = folder(data).join(format!("{name}.json"));
    let Ok(text) = serde_json::to_vec(files) else {
        return false;
    };
    let_come_to_front();
    if write_whole(&request, &text).is_err() {
        return false;
    }
    let started = Instant::now();
    while started.elapsed() < patience {
        if !request.exists() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    // Claimed at the last moment, the claimant is about to remove it.
    for _ in 0..50 {
        if let Some(there) = end(&request) {
            return there.is_none();
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    !request.exists()
}

/// Ends a request, for its claimant or its sender. `None` when somebody else is ending it; else its text, which is `None`
/// when it had ended before.
fn end(request: &Path) -> Option<Option<Vec<u8>>> {
    let mine = request.with_extension("mine");
    File::create_new(&mine).ok()?;
    let text = std::fs::read(request).ok();
    // One that cannot be removed keeps its `.mine`, so that nobody opens it again.
    if text.is_none() || std::fs::remove_file(request).is_ok() {
        let _ = std::fs::remove_file(&mine);
    }
    Some(text)
}

/// Claims the requests that wait, and gives the files of each.
pub fn claim(data: &Path) -> Vec<Vec<PathBuf>> {
    let mut requests: Vec<PathBuf> = std::fs::read_dir(folder(data))
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|end| end == "json"))
        .collect();
    requests.sort();
    requests.iter().filter_map(|request| claim_one(request)).collect()
}

/// Claims one request, unless another IDE or its sender is first.
fn claim_one(request: &Path) -> Option<Vec<PathBuf>> {
    let written = std::fs::metadata(request).and_then(|about| about.modified()).ok()?;
    let text = end(request)??;
    if written.elapsed().is_ok_and(|age| age > OLD) {
        return None;
    }
    serde_json::from_slice(&text).ok()
}

/// Claims requests from now on, on a thread of its own, until nobody listens.
pub fn watch(data: &Path) -> Receiver<Vec<PathBuf>> {
    let (send, requests) = unbounded();
    let data = data.to_path_buf();
    std::thread::spawn(move || {
        while !send.is_closed() {
            for files in claim(&data) {
                let _ = send.try_send(files);
            }
            std::thread::sleep(LOOK);
        }
    });
    requests
}

/// Lets the running IDE bring its window to the front. Windows gives that right to the program the user has just
/// started, which is this one.
fn let_come_to_front() {
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::{ASFW_ANY, AllowSetForegroundWindow};
        // SAFETY: it takes a number and touches no memory of this program.
        unsafe { AllowSetForegroundWindow(ASFW_ANY) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::window_tests::Scratch;

    /// The paths of files with these names.
    fn files(names: &[&str]) -> Vec<PathBuf> {
        names.iter().map(PathBuf::from).collect()
    }

    /// The names left in the folder of the requests.
    fn left(data: &Path) -> Vec<String> {
        let entries = std::fs::read_dir(folder(data)).unwrap().flatten();
        entries
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect()
    }

    /// Reads a command line of these words.
    fn read(words: &[&str]) -> Result<Asked, String> {
        read_arguments(words.iter().map(OsString::from))
    }

    #[test]
    fn the_command_line_names_files_or_a_check() {
        let here = std::env::current_dir().unwrap();
        assert_eq!(read(&[]), Ok(Asked::Window(vec![])));
        assert_eq!(
            read(&["a.bas", "my games/b.bas"]),
            Ok(Asked::Window(vec![
                here.join("a.bas"),
                std::path::absolute("my games/b.bas").unwrap()
            ]))
        );
        assert_eq!(read(&["--check", "report.txt"]), Ok(Asked::Check("report.txt".into())));
        assert!(read(&["--check"]).is_err());
    }

    #[test]
    fn a_request_is_claimed_by_one_of_two() {
        let scratch = Scratch::new();
        std::thread::scope(|scope| {
            let sent = scope.spawn(|| hand_over(&scratch.0, &files(&["a.bas", "b.bas"]), Duration::from_secs(20)));
            let claimant = || {
                let started = Instant::now();
                let mut got = Vec::new();
                while started.elapsed() < Duration::from_secs(2) {
                    got.extend(claim(&scratch.0));
                }
                got
            };
            let (one, two) = (scope.spawn(claimant), scope.spawn(claimant));
            let got = [one.join().unwrap(), two.join().unwrap()].concat();
            assert_eq!(got, [files(&["a.bas", "b.bas"])]);
            assert!(sent.join().unwrap());
        });
        assert!(left(&scratch.0).is_empty(), "{:?}", left(&scratch.0));
    }

    /// Whoever comes first, a request is opened by the one it was sent to or by its sender, never by both or neither.
    #[test]
    fn a_request_claimed_as_it_is_taken_back_is_opened_once() {
        let scratch = Scratch::new();
        let mut claimed = 0;
        for _ in 0..200 {
            std::thread::scope(|scope| {
                let sent = scope.spawn(|| hand_over(&scratch.0, &files(&["a.bas"]), Duration::from_millis(1)));
                let mut got = 0;
                while !sent.is_finished() {
                    got += claim(&scratch.0).len();
                }
                got += claim(&scratch.0).len();
                assert_eq!(got, usize::from(sent.join().unwrap()));
                claimed += got;
            });
        }
        assert!(left(&scratch.0).is_empty(), "{:?} after {claimed}", left(&scratch.0));
    }

    #[test]
    fn a_request_nobody_claims_is_taken_back() {
        let scratch = Scratch::new();
        assert!(!hand_over(&scratch.0, &files(&["a.bas"]), Duration::from_millis(50)));
        assert!(claim(&scratch.0).is_empty(), "it is not opened later");
        assert!(left(&scratch.0).is_empty());
    }

    #[test]
    fn three_requests_at_once_all_arrive() {
        let scratch = Scratch::new();
        let data = scratch.0.as_path();
        let requests = watch(data);
        std::thread::scope(|scope| {
            let senders = ["a.bas", "b.bas", "c.bas"]
                .map(|name| scope.spawn(move || hand_over(data, &[PathBuf::from(name)], Duration::from_secs(20))));
            assert!(senders.into_iter().all(|sender| sender.join().unwrap()));
        });
        let mut got: Vec<_> = (0..3).map(|_| smol::block_on(requests.recv()).unwrap()).collect();
        got.sort();
        assert_eq!(got, [files(&["a.bas"]), files(&["b.bas"]), files(&["c.bas"])]);
    }

    #[test]
    fn a_request_whose_sender_is_gone_is_not_opened_much_later() {
        let scratch = Scratch::new();
        let request = folder(&scratch.0).join("1-1.json");
        write_whole(&request, br#"["a.bas"]"#).unwrap();
        let old = std::time::SystemTime::now() - OLD * 2;
        File::options()
            .write(true)
            .open(&request)
            .unwrap()
            .set_modified(old)
            .unwrap();
        assert!(claim(&scratch.0).is_empty());
        assert!(left(&scratch.0).is_empty());
    }

    #[test]
    fn only_one_ide_starts_at_a_time() {
        let scratch = Scratch::new();
        let first = starting(&scratch.0).unwrap();
        let second = File::options()
            .write(true)
            .open(folder(&scratch.0).join("starting"))
            .unwrap();
        assert!(second.try_lock().is_err());
        drop(first);
        assert!(second.try_lock().is_ok());
    }
}
