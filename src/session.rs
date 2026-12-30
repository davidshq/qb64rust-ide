//! What the IDE remembers from one start to the next: the open files, their unsaved text, the panels' sizes, the
//! window's place and the recent files (design D3 to D5 of the OpenSpec change `files-and-session`). Nothing here
//! knows about the window.
//!
//! Each running IDE holds one folder of `sessions\`, by a lock that the system frees when it ends, however it ends:
//!
//! ```text
//! sessions\1\lock          held while the IDE runs
//! sessions\1\session.json  the open files and the rest
//! sessions\1\unsaved\      one text for each file with unsaved changes, and beside it what is known of the file
//! ```

use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::files::{Format, moved, name_of, same_path, write_whole};

/// The number of the folder's format, for a later IDE that changes it.
const VERSION: u32 = 1;

/// The most recent files that are listed.
const RECENT: usize = 10;

/// The most closed tabs that can be reopened.
pub const CLOSED: usize = 10;

/// The most sessions looked at, so that a folder that cannot be locked at all ends the search.
const SESSIONS: usize = 100;

/// An open file, as the session keeps it. The same goes beside its unsaved text, so that the text finds its file
/// when `session.json` is damaged.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct TabState {
    /// The file; for a program never saved, where it was built.
    pub path: PathBuf,
    /// Whether the user chose `path`.
    pub named: bool,
    /// Whether it is a program made in the IDE that still takes UTF-8 as its encoding.
    pub fresh: bool,
    /// Whether it is the program the IDE started with.
    pub started: bool,
    /// Whether the line that declares UTF-8 was added already.
    pub declared: bool,
    /// Whether it is the tab that clicks in the tree reuse.
    pub looked: bool,
    /// How it is written.
    pub format: Format,
    /// How the file on disk is written, which differs after a conversion that is not saved.
    pub saved_format: Format,
    /// The hash of the file's bytes when the IDE last read or wrote it.
    pub disk: String,
    /// The cursor's line, from 0.
    pub line: u32,
    /// The cursor's column, from 0.
    pub column: u32,
    /// How far the code is scrolled down, in pixels.
    pub scroll: f64,
    /// The name of its unsaved text, if it has one.
    pub unsaved: Option<String>,
}

/// A closed tab that can be opened again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Closed {
    /// The file.
    pub path: PathBuf,
    /// The cursor's line, from 0.
    pub line: u32,
    /// The cursor's column, from 0.
    pub column: u32,
}

/// Where the window was, in logical pixels, inside its frame.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct WindowPlace {
    /// Its left edge.
    pub x: f32,
    /// Its top edge.
    pub y: f32,
    /// Its width.
    pub width: f32,
    /// Its height.
    pub height: f32,
    /// Whether it fills the screen; the numbers are then those it goes back to.
    pub maximized: bool,
}

/// What `session.json` holds.
#[derive(Debug, Clone, PartialEq, Default, Serialize)]
pub struct State {
    /// The format's number.
    pub version: u32,
    /// The open files in their order.
    pub tabs: Vec<TabState>,
    /// The index of the one in front.
    pub front: usize,
    /// The closed ones, the last closed at the end.
    pub closed: Vec<Closed>,
    /// The window's place.
    pub window: Option<WindowPlace>,
    /// The sizes of the left, right and bottom panel, for those the user has opened.
    pub panels: [Option<f32>; 3],
    /// Whether the left panel was closed. It is open at a start otherwise.
    pub left_closed: bool,
    /// Whether the Outline below the tree was open.
    pub outline_open: bool,
    /// The folder the user opened.
    pub folder: Option<PathBuf>,
}

impl State {
    /// Reads `session.json`. An entry that is not understood is left out and counted; text that is not JSON, or no
    /// session, is an error.
    fn read(text: &str) -> Result<(Self, usize), String> {
        /// The part named `key`, or its default when it is missing; counts one that is not understood.
        fn part<T: serde::de::DeserializeOwned + Default>(value: &Value, key: &str, lost: &mut usize) -> T {
            let Some(found) = value.get(key) else {
                return T::default();
            };
            serde_json::from_value(found.clone()).unwrap_or_else(|_| {
                *lost += 1;
                T::default()
            })
        }
        /// The entries of the list named `key` that are understood; counts the others.
        fn list<T: serde::de::DeserializeOwned>(value: &Value, key: &str, lost: &mut usize) -> Vec<T> {
            let entries = value.get(key).and_then(Value::as_array).cloned().unwrap_or_default();
            let count = entries.len();
            let read: Vec<T> = entries
                .into_iter()
                .filter_map(|entry| serde_json::from_value(entry).ok())
                .collect();
            *lost += count - read.len();
            read
        }
        let value: Value = serde_json::from_str(text).map_err(|error| error.to_string())?;
        if !value.get("tabs").is_some_and(Value::is_array) {
            return Err("it holds no list of files".into());
        }
        let mut lost = 0;
        let state = Self {
            version: part(&value, "version", &mut lost),
            tabs: list(&value, "tabs", &mut lost),
            front: part(&value, "front", &mut lost),
            closed: list(&value, "closed", &mut lost),
            window: part(&value, "window", &mut lost),
            panels: part(&value, "panels", &mut lost),
            left_closed: part(&value, "left_closed", &mut lost),
            outline_open: part(&value, "outline_open", &mut lost),
            folder: part(&value, "folder", &mut lost),
        };
        Ok((state, lost))
    }
}

/// What a start brings back.
#[derive(Debug, Default)]
pub struct Restored {
    /// The files that were open, each with its unsaved text, then the texts that belong to none of them.
    pub tabs: Vec<(TabState, Option<String>)>,
    /// The index of the one that was in front.
    pub front: usize,
    /// The closed tabs.
    pub closed: Vec<Closed>,
    /// The window's place.
    pub window: Option<WindowPlace>,
    /// The panels' sizes.
    pub panels: [Option<f32>; 3],
    /// Whether the left panel stays closed.
    pub left_closed: bool,
    /// Whether the Outline is open.
    pub outline_open: bool,
    /// The folder the user had opened.
    pub folder: Option<PathBuf>,
    /// What could not be read, as sentences for the status line.
    pub problems: Vec<String>,
}

impl Restored {
    /// Gives each file one tab, when two IDEs had it open. A tab with no unsaved text takes the other's. Of two texts
    /// that differ, the second becomes a program never saved, and that is said.
    fn one_tab_for_each_file(&mut self) {
        let mut tabs: Vec<(TabState, Option<String>)> = Vec::new();
        for (mut tab, text) in std::mem::take(&mut self.tabs) {
            let open = tabs
                .iter_mut()
                .find(|(other, _)| tab.named && other.named && same_path(&other.path, &tab.path));
            match open {
                Some((_, old)) if text.is_none() || *old == text => {}
                Some(open) if open.1.is_none() => *open = (tab, text),
                Some(_) => {
                    let name = name_of(&tab.path);
                    self.problems
                        .push(format!("A second unsaved text of {name} is in an Untitled tab"));
                    tab.named = false;
                    tabs.push((tab, text));
                }
                None => tabs.push((tab, text)),
            }
        }
        self.tabs = tabs;
    }
}

/// The session folder this IDE holds.
pub struct Session {
    /// The folder, or why there is none.
    folder: Result<PathBuf, String>,
    /// The open lock file; the lock lasts as long as it.
    _lock: Option<File>,
    /// Session folders nobody held, whose texts this IDE took over, with their locks. They are emptied after the
    /// first write of this IDE's own.
    taken: Vec<(PathBuf, File, BTreeSet<String>)>,
    /// The texts in `unsaved\` that this IDE wrote or read, with what was written, so that an unchanged one is not
    /// written again. A text it could not read is not among them, and stays.
    written: BTreeMap<String, Option<(String, String)>>,
    /// The number of the next text. No name is used twice, so a text is never written over another's.
    next: u64,
    /// `session.json` as last written.
    state: String,
}

impl Session {
    /// Takes the first session folder in the data folder `data` that no other IDE holds, reads what it holds, and
    /// takes over the unsaved texts of the others that nobody holds.
    pub fn open(data: &Path) -> (Self, Restored) {
        let sessions = data.join("sessions");
        let mut restored = Restored::default();
        let mut session = Self {
            folder: Err("the folder of the sessions could not be used".into()),
            _lock: None,
            taken: Vec::new(),
            written: BTreeMap::new(),
            next: 1,
            state: String::new(),
        };
        for n in 1..=SESSIONS {
            let folder = sessions.join(n.to_string());
            if session.folder.is_ok() && !folder.is_dir() {
                continue;
            }
            match lock(&folder) {
                Ok(Some(held)) if session.folder.is_err() => {
                    session.read_own(&folder, &mut restored);
                    session._lock = Some(held);
                    session.folder = Ok(folder);
                }
                Ok(Some(held)) => {
                    let texts = texts(&folder);
                    let names = texts.keys().cloned().collect();
                    // The names are the other folder's; here each text gets one of its own.
                    let unnamed = |tab| TabState { unsaved: None, ..tab };
                    restored
                        .tabs
                        .extend(texts.into_values().map(|(tab, text)| (unnamed(tab), Some(text))));
                    session.taken.push((folder, held, names));
                }
                Ok(None) => {}
                Err(error) => {
                    if session.folder.is_err() {
                        session.folder = Err(error.to_string());
                        break;
                    }
                }
            }
        }
        restored.one_tab_for_each_file();
        (session, restored)
    }

    /// Reads this IDE's own folder into `restored`.
    fn read_own(&mut self, folder: &Path, restored: &mut Restored) {
        let mut texts = texts(folder);
        for entry in std::fs::read_dir(folder.join("unsaved"))
            .into_iter()
            .flatten()
            .flatten()
        {
            let number = entry.path().file_stem().and_then(|s| s.to_str()?.parse::<u64>().ok());
            self.next = self.next.max(number.map_or(0, |n| n + 1));
        }
        self.written = texts.keys().map(|name| (name.clone(), None)).collect();
        let file = folder.join("session.json");
        match std::fs::read_to_string(&file).map_err(|e| (e.kind(), e.to_string())) {
            Ok(text) => match State::read(&text) {
                Ok((state, lost)) => {
                    if lost > 0 {
                        keep_damaged(&file, &mut restored.problems, &format!("{lost} of its entries"));
                    }
                    restored.front = state.front;
                    restored.closed = state.closed;
                    restored.window = state.window;
                    restored.panels = state.panels;
                    restored.left_closed = state.left_closed;
                    restored.outline_open = state.outline_open;
                    restored.folder = state.folder;
                    restored.tabs = state
                        .tabs
                        .into_iter()
                        .map(|tab| {
                            let text = tab.unsaved.as_ref().and_then(|name| texts.remove(name));
                            (tab, text.map(|(_, text)| text))
                        })
                        .collect();
                }
                Err(error) => keep_damaged(&file, &mut restored.problems, &error),
            },
            Err((std::io::ErrorKind::NotFound, _)) => {}
            Err((_, error)) => keep_damaged(&file, &mut restored.problems, &error),
        }
        // What is left belongs to no file of the session, as when it could not be read.
        restored
            .tabs
            .extend(texts.into_values().map(|(tab, text)| (tab, Some(text))));
    }

    /// Writes the session: first the unsaved texts, one for each tab that has one, then `session.json`, and then
    /// removes the texts that are no longer needed. `names` holds each tab's name for its text, and gets one for a
    /// tab that had none.
    pub fn keep(&mut self, mut state: State, texts: Vec<Option<String>>) -> Result<Vec<Option<String>>, String> {
        let folder = self.folder.clone()?;
        let unsaved = folder.join("unsaved");
        state.version = VERSION;
        let mut names = Vec::new();
        for (tab, text) in state.tabs.iter_mut().zip(texts) {
            let Some(text) = text else {
                tab.unsaved = None;
                names.push(None);
                continue;
            };
            let name = tab.unsaved.take().filter(|n| self.written.contains_key(n));
            let name = name.unwrap_or_else(|| {
                self.next += 1;
                (self.next - 1).to_string()
            });
            tab.unsaved = Some(name.clone());
            let about = serde_json::to_string(tab).map_err(|e| e.to_string())?;
            let now = Some((text, about));
            if self.written.get(&name) != Some(&now) {
                let (text, about) = now.as_ref().expect("made above");
                let write = |end: &str, content: &str| {
                    write_whole(&unsaved.join(format!("{name}.{end}")), content.as_bytes()).map_err(|e| e.to_string())
                };
                write("bas", text)?;
                write("json", about)?;
                self.written.insert(name.clone(), now);
            }
            names.push(Some(name));
        }
        let text = serde_json::to_string_pretty(&state).map_err(|e| e.to_string())?;
        if text != self.state {
            write_whole(&folder.join("session.json"), text.as_bytes()).map_err(|e| e.to_string())?;
            self.state = text;
        }
        let used: BTreeSet<&String> = names.iter().flatten().collect();
        self.written.retain(|name, _| {
            let keep = used.contains(name);
            if !keep {
                remove_text(&folder, name);
            }
            keep
        });
        // The texts taken from other sessions are in this one now.
        for (folder, _lock, names) in self.taken.drain(..) {
            for name in names {
                remove_text(&folder, &name);
            }
            let _ = std::fs::remove_file(folder.join("session.json"));
        }
        Ok(names)
    }
}

/// Whether an IDE runs that holds a session in the data folder `data`. The caller holds `opening::starting`: a look
/// takes a free lock for a moment, and an IDE that starts then would take that session for held.
pub fn one_runs(data: &Path) -> bool {
    (1..=SESSIONS).any(|n| {
        let lock = File::options()
            .write(true)
            .open(data.join("sessions").join(n.to_string()).join("lock"));
        lock.is_ok_and(|lock| matches!(lock.try_lock(), Err(std::fs::TryLockError::WouldBlock)))
    })
}

/// Locks the session folder `folder`, making it when it is not there. `None` when another IDE holds it.
fn lock(folder: &Path) -> std::io::Result<Option<File>> {
    std::fs::create_dir_all(folder)?;
    let file = File::options()
        .create(true)
        .write(true)
        .truncate(false)
        .open(folder.join("lock"))?;
    match file.try_lock() {
        Ok(()) => Ok(Some(file)),
        Err(std::fs::TryLockError::WouldBlock) => Ok(None),
        Err(std::fs::TryLockError::Error(error)) => Err(error),
    }
}

/// The unsaved texts in a session folder by their names. A text whose `.json` is missing or damaged is a program
/// never saved.
fn texts(folder: &Path) -> BTreeMap<String, (TabState, String)> {
    let mut found = BTreeMap::new();
    for entry in std::fs::read_dir(folder.join("unsaved"))
        .into_iter()
        .flatten()
        .flatten()
    {
        let path = entry.path();
        if path.extension().is_none_or(|e| e != "bas") {
            continue;
        }
        let (Some(name), Ok(text)) = (
            path.file_stem().and_then(|s| s.to_str()),
            std::fs::read_to_string(&path),
        ) else {
            continue;
        };
        let about = std::fs::read_to_string(path.with_extension("json")).ok();
        let tab = about.and_then(|a| serde_json::from_str(&a).ok()).unwrap_or(TabState {
            fresh: true,
            ..TabState::default()
        });
        found.insert(name.to_string(), (tab, text));
    }
    found
}

/// Removes an unsaved text of the IDE's own.
fn remove_text(folder: &Path, name: &str) {
    for end in ["bas", "json"] {
        let _ = std::fs::remove_file(folder.join("unsaved").join(format!("{name}.{end}")));
    }
}

/// Keeps a `session.json` that could not be read whole under another name, and says so.
fn keep_damaged(file: &Path, problems: &mut Vec<String>, why: &str) {
    let mut kept = file.with_file_name("session-damaged.json");
    let mut n = 2;
    while kept.exists() {
        kept = file.with_file_name(format!("session-damaged-{n}.json"));
        n += 1;
    }
    let _ = std::fs::copy(file, &kept);
    problems.push(format!("The last session could not be read ({why})"));
}

/// The list of recent files, which all running IDEs share. It is read again before each change.
pub struct Recent {
    file: PathBuf,
}

impl Recent {
    /// The list in the data folder `data`.
    pub fn new(data: &Path) -> Self {
        Self {
            file: data.join("recent.json"),
        }
    }

    /// The files, the newest first. A list that cannot be read is empty.
    pub fn list(&self) -> Vec<PathBuf> {
        let text = std::fs::read_to_string(&self.file).unwrap_or_default();
        serde_json::from_str(&text).unwrap_or_default()
    }

    /// Puts `path` first.
    pub fn add(&self, path: &Path) {
        let mut list = self.without(path);
        list.insert(0, path.to_path_buf());
        list.truncate(RECENT);
        self.write(&list);
    }

    /// Takes `path` off the list, with what is in it when it is a folder.
    pub fn remove(&self, path: &Path) {
        self.write(&self.without(path));
    }

    /// The file or the folder `old` was renamed to `new`.
    pub fn renamed(&self, old: &Path, new: &Path) {
        let list = self.list();
        if list.iter().any(|path| moved(path, old, new).is_some()) {
            let to = |path: PathBuf| moved(&path, old, new).unwrap_or(path);
            self.write(&list.into_iter().map(to).collect::<Vec<_>>());
        }
    }

    /// The list without `path` and what is in it.
    fn without(&self, path: &Path) -> Vec<PathBuf> {
        let mut list = self.list();
        list.retain(|other| moved(other, path, path).is_none());
        list
    }

    /// Writes the list. One that cannot be written is as it was, which only costs an entry of a menu.
    fn write(&self, list: &[PathBuf]) {
        if let Ok(text) = serde_json::to_string_pretty(list) {
            let _ = write_whole(&self.file, text.as_bytes());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::{Encoding, Ending};
    use crate::window_tests::Scratch;

    /// The state of a named file at a line.
    fn tab(path: &str, line: u32) -> TabState {
        TabState {
            path: path.into(),
            named: true,
            line,
            ..TabState::default()
        }
    }

    /// A state with these tabs, the second in front.
    fn state(tabs: Vec<TabState>) -> State {
        State {
            tabs,
            front: 1,
            ..State::default()
        }
    }

    /// The paths and texts of what came back.
    fn shown(restored: &Restored) -> Vec<(String, Option<&str>)> {
        restored
            .tabs
            .iter()
            .map(|(tab, text)| (tab.path.to_string_lossy().into_owned(), text.as_deref()))
            .collect()
    }

    #[test]
    fn a_session_comes_back() {
        let scratch = Scratch::new();
        let (mut session, first) = Session::open(&scratch.0);
        assert!(first.tabs.is_empty() && first.problems.is_empty());
        let mut kept = state(vec![tab("a.bas", 3), tab("b.bas", 200)]);
        kept.tabs[1].format = Format {
            encoding: Encoding::Utf8,
            ending: Ending::Lf,
            mark: true,
        };
        kept.panels[1] = Some(500.);
        kept.window = Some(WindowPlace {
            x: 1.,
            y: 2.,
            width: 800.,
            height: 600.,
            maximized: true,
        });
        kept.closed = vec![Closed {
            path: "c.bas".into(),
            line: 40,
            column: 2,
        }];
        let names = session.keep(kept.clone(), vec![None, Some("é日".into())]).unwrap();
        assert_eq!(names, [None, Some("1".to_string())]);
        drop(session);

        let (_session, back) = Session::open(&scratch.0);
        assert_eq!(shown(&back), [("a.bas".into(), None), ("b.bas".into(), Some("é日"))]);
        assert_eq!(back.tabs[1].0.format, kept.tabs[1].format);
        assert_eq!((back.tabs[1].0.line, back.front), (200, 1));
        assert_eq!((back.panels, back.window), (kept.panels, kept.window));
        assert_eq!(back.closed, kept.closed);
        assert!(back.problems.is_empty());
    }

    /// A session of an IDE that knew no folder reads as one with none opened.
    #[test]
    fn a_session_without_a_folder_is_read() {
        let (read, lost) = State::read(r#"{ "version": 1, "tabs": [], "front": 0 }"#).unwrap();
        assert_eq!((read.folder, lost), (None, 0));
        let (read, lost) = State::read(r#"{ "tabs": [], "folder": "games" }"#).unwrap();
        assert_eq!((read.folder, lost), (Some("games".into()), 0));
    }

    /// A text saved or thrown away is removed; one that stays keeps its name.
    #[test]
    fn a_text_no_longer_needed_goes() {
        let scratch = Scratch::new();
        let (mut session, _) = Session::open(&scratch.0);
        let tabs = vec![tab("a.bas", 0), tab("b.bas", 0)];
        let names = session
            .keep(state(tabs.clone()), vec![Some("A".into()), Some("B".into())])
            .unwrap();
        let mut again = tabs;
        again[1].unsaved = names[1].clone();
        assert_eq!(
            session.keep(state(again), vec![None, Some("B2".into())]).unwrap()[1],
            names[1]
        );
        let left: Vec<_> = texts(&scratch.0.join("sessions").join("1")).into_values().collect();
        assert_eq!(left.len(), 1);
        assert_eq!(left[0].1, "B2");
    }

    #[test]
    fn a_damaged_session_still_gives_the_texts() {
        let scratch = Scratch::new();
        let (mut session, _) = Session::open(&scratch.0);
        let tabs = vec![tab("a.bas", 0), tab("b.bas", 0)];
        session
            .keep(state(tabs), vec![Some("A".into()), Some("B".into())])
            .unwrap();
        drop(session);
        let folder = scratch.0.join("sessions").join("1");
        std::fs::write(folder.join("session.json"), "{ \"tabs\": [").unwrap();

        let (_session, back) = Session::open(&scratch.0);
        assert_eq!(shown(&back), [("a.bas".into(), Some("A")), ("b.bas".into(), Some("B"))]);
        assert_eq!(back.problems.len(), 1);
        let damaged = std::fs::read_to_string(folder.join("session-damaged.json")).unwrap();
        assert_eq!(damaged, "{ \"tabs\": [");
    }

    /// One entry that is not understood costs only itself, and its text is still opened.
    #[test]
    fn a_damaged_entry_costs_only_itself() {
        let scratch = Scratch::new();
        let (mut session, _) = Session::open(&scratch.0);
        let tabs = vec![tab("a.bas", 0), tab("b.bas", 0)];
        session.keep(state(tabs), vec![Some("A".into()), None]).unwrap();
        drop(session);
        let file = scratch.0.join("sessions").join("1").join("session.json");
        let mut value: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
        value["tabs"][0]["line"] = "three".into();
        std::fs::write(&file, value.to_string()).unwrap();

        let (_session, back) = Session::open(&scratch.0);
        assert_eq!(shown(&back), [("b.bas".into(), None), ("a.bas".into(), Some("A"))]);
        assert_eq!(back.problems.len(), 1, "{:?}", back.problems);
    }

    /// Two IDEs at once have a session each. When both have ended, the next start has the first one's files and the
    /// second one's unsaved text, and the second's folder is emptied only once the text is kept again.
    #[test]
    fn two_sessions_do_not_disturb_each_other() {
        let scratch = Scratch::new();
        let (mut first, _) = Session::open(&scratch.0);
        first.keep(state(vec![tab("a.bas", 0)]), vec![None]).unwrap();
        assert!(one_runs(&scratch.0));
        let (mut second, back) = Session::open(&scratch.0);
        assert!(back.tabs.is_empty(), "the second starts without the first one's files");
        second
            .keep(state(vec![tab("b.bas", 0)]), vec![Some("B".into())])
            .unwrap();
        drop((first, second));
        assert!(!one_runs(&scratch.0));

        let other = scratch.0.join("sessions").join("2");
        let (mut session, back) = Session::open(&scratch.0);
        assert_eq!(shown(&back), [("a.bas".into(), None), ("b.bas".into(), Some("B"))]);
        assert_eq!(texts(&other).len(), 1, "still there until it is kept");
        let (tabs, kept): (Vec<_>, Vec<_>) = back.tabs.into_iter().unzip();
        session.keep(state(tabs), kept).unwrap();
        assert!(texts(&other).is_empty());
        assert_eq!(texts(&scratch.0.join("sessions").join("1")).len(), 1);
    }

    /// Two IDEs had one file open. The next start has it once, and no unsaved text is lost.
    #[test]
    fn a_file_of_two_sessions_has_one_tab() {
        /// What comes back of the first IDE's text and the second's: whether each tab is named, its text, and how
        /// much is said.
        fn back(first_text: Option<&str>, second_text: Option<&str>) -> (Vec<(bool, Option<String>)>, usize) {
            let scratch = Scratch::new();
            let (mut first, _) = Session::open(&scratch.0);
            let (mut second, _) = Session::open(&scratch.0);
            for (session, text) in [(&mut first, first_text), (&mut second, second_text)] {
                let texts = vec![text.map(str::to_string)];
                session.keep(state(vec![tab("a.bas", 0)]), texts).unwrap();
            }
            drop((first, second));
            let (_session, back) = Session::open(&scratch.0);
            let tabs = back.tabs.into_iter().map(|(tab, text)| (tab.named, text)).collect();
            (tabs, back.problems.len())
        }
        let text = |text: &str| Some(text.to_string());
        assert_eq!(back(None, Some("B")), (vec![(true, text("B"))], 0));
        assert_eq!(back(Some("A"), None), (vec![(true, text("A"))], 0));
        assert_eq!(back(Some("A"), Some("A")), (vec![(true, text("A"))], 0));
        assert_eq!(
            back(Some("A"), Some("B")),
            (vec![(true, text("A")), (false, text("B"))], 1)
        );
    }

    /// With no folder to write to, the IDE starts, and keeping says why it failed.
    #[test]
    fn a_folder_that_cannot_be_written_is_said() {
        let scratch = Scratch::new();
        std::fs::write(scratch.0.join("sessions"), b"a file in the folder's place").unwrap();
        let (mut session, back) = Session::open(&scratch.0);
        assert!(back.tabs.is_empty());
        assert!(session.keep(State::default(), vec![]).is_err());
    }

    #[test]
    fn recent_files_are_the_newest_first_and_ten_at_most() {
        let scratch = Scratch::new();
        let recent = Recent::new(&scratch.0);
        assert!(recent.list().is_empty());
        for n in 0..12 {
            recent.add(Path::new(&format!("{n}.bas")));
        }
        recent.add(Path::new("5.bas"));
        let list = recent.list();
        assert_eq!(list.len(), RECENT);
        assert_eq!(list[..3], [PathBuf::from("5.bas"), "11.bas".into(), "10.bas".into()]);
        recent.remove(Path::new("5.bas"));
        assert_eq!(recent.list().len(), RECENT - 1);
    }
}
