//! Find in Files without the window: the text to find, the walk over a folder and the matches in it (design D5 to D7 of
//! the OpenSpec change `files-and-search`).

use std::cmp::Ordering;
use std::io::Read as _;
use std::iter::Peekable;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering as Atomic};

use gpui_kit::SharedString;
use ignore::{DirEntry, WalkBuilder};
use regex::{Regex, RegexBuilder};

use crate::files::{LOOKED_AT, assumed, choose_encoding, decode, is_text, path_key, same_path};
use crate::folder::contains;

/// The most lines that a search lists.
pub const MOST_LINES: usize = 2000;

/// The largest file that is searched when it is not open, in bytes.
const LARGEST: u64 = 4 * 1024 * 1024;

/// How many characters of a line are shown before its first match, when there are many.
const BEFORE: usize = 40;

/// How many characters of a line are shown.
const SHOWN: usize = 240;

/// What to look for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Query {
    /// The text, as typed.
    pub text: String,
    /// Whether the case of its letters counts.
    pub match_case: bool,
    /// Whether a letter, a digit or `_` beside a match rules it out.
    pub whole_word: bool,
}

/// A [`Query`] made ready.
#[derive(Debug, Clone)]
pub struct Finder {
    pattern: Regex,
    whole_word: bool,
}

/// Whether a character is part of a word.
fn in_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

impl Finder {
    /// `None` when there is nothing to look for, or when the text is far too long.
    pub fn new(query: &Query) -> Option<Self> {
        if query.text.is_empty() {
            return None;
        }
        let pattern = RegexBuilder::new(&regex::escape(&query.text))
            .case_insensitive(!query.match_case)
            .build()
            .ok()?;
        Some(Self {
            pattern,
            whole_word: query.whole_word,
        })
    }

    /// The bytes of each match in `text`, in order. No two overlap.
    pub fn matches(&self, text: &str) -> Vec<Range<usize>> {
        let mut found = Vec::new();
        let mut from = 0;
        while let Some(one) = self.pattern.find_at(text, from) {
            let beside = || text[..one.start()].ends_with(in_word) || text[one.end()..].starts_with(in_word);
            if self.whole_word && beside() {
                // The next one may start inside this one.
                from = one.start() + one.as_str().chars().next().map_or(1, char::len_utf8);
            } else {
                found.push(one.range());
                from = one.end();
            }
        }
        found
    }
}

/// A line with a match.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    /// Its number, from 0.
    pub number: u32,
    /// The columns of its matches in UTF-16 units, from 0.
    pub columns: Vec<Range<u32>>,
    /// Its text around the first match.
    pub text: String,
    /// The bytes of the matches in that text.
    pub marks: Vec<Range<usize>>,
}

/// The lines of `text` that hold `matches`, which are in order.
pub fn lines(text: &str, matches: &[Range<usize>]) -> Vec<Line> {
    let mut lines = Vec::new();
    let (mut start, mut number) = (0, 0);
    let mut rest = matches;
    while let Some(first) = rest.first() {
        let between = &text[start..first.start];
        number += between.matches('\n').count();
        start += between.rfind('\n').map_or(0, |end| end + 1);
        let end = text[first.end..].find('\n').map_or(text.len(), |end| first.end + end);
        let (here, later) = rest.split_at(rest.partition_point(|one| one.start < end));
        rest = later;
        // Counted from match to match, so that a line of many costs no more than its length.
        let (mut at, mut units) = (start, 0);
        let mut column = |to: usize| {
            units += text[at..to].encode_utf16().count();
            at = to;
            u32::try_from(units).unwrap_or(u32::MAX)
        };
        let columns = here.iter().map(|one| column(one.start)..column(one.end)).collect();
        let (shown, marks) = shown(&text[start..end], start, here);
        lines.push(Line {
            number: u32::try_from(number).unwrap_or(u32::MAX),
            columns,
            text: shown,
            marks,
        });
    }
    lines
}

/// A line as it is listed: without its indent, cut around the first match, and with the matches' places in what is left.
/// `start` is where the line starts in the text that `matches` are places in.
fn shown(line: &str, start: usize, matches: &[Range<usize>]) -> (String, Vec<Range<usize>>) {
    let first = matches[0].start - start;
    let indent = line.len() - line.trim_start().len();
    let mut from = indent.min(first);
    let mut lead = "";
    if let Some((at, _)) = line[from..first].char_indices().rev().nth(BEFORE) {
        // That one is a character too many.
        from += at + line[from + at..].chars().next().map_or(0, char::len_utf8);
        lead = "…";
    }
    let to = line[from..]
        .char_indices()
        .nth(SHOWN)
        .map_or(line.len(), |(at, _)| from + at);
    let mut text = lead.to_string();
    // A control character, such as a tab, has no width of its own here.
    let plain = |c: char| if c.is_ascii_control() { ' ' } else { c };
    text.extend(line[from..to].chars().map(plain));
    if to < line.len() {
        text.push('…');
    }
    let place = |at: usize| (at - start).clamp(from, to) - from + lead.len();
    let marks = matches.iter().map(|one| place(one.start)..place(one.end));
    (text, marks.filter(|mark| !mark.is_empty()).collect())
}

/// A file that is open, with its text in the window.
#[derive(Debug, Clone)]
pub struct OpenText {
    /// The file.
    pub path: PathBuf,
    /// The text.
    pub text: SharedString,
}

/// Where to look.
#[derive(Debug, Clone, Default)]
pub struct Scope {
    /// The folder, whose `.gitignore` files count. With none, the open files are searched.
    pub folder: Option<PathBuf>,
    /// The only folder in it to look in.
    pub only: Option<PathBuf>,
    /// The open files.
    pub open: Vec<OpenText>,
}

/// What a search and the window tell each other while it runs.
#[derive(Debug, Default)]
pub struct Progress {
    /// Set to end the search.
    pub stop: AtomicBool,
    /// How many files it has looked in.
    pub looked: AtomicUsize,
}

/// A file with matches.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FoundFile {
    /// The file.
    pub path: PathBuf,
    /// Its lines with a match.
    pub lines: Vec<Line>,
}

/// Why a search ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum End {
    /// It looked everywhere.
    #[default]
    Whole,
    /// It was stopped.
    Stopped,
    /// It found [`MOST_LINES`].
    Full,
}

/// What a search found.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Found {
    /// The files with matches, in the order of their paths.
    pub files: Vec<FoundFile>,
    /// How many files it looked in.
    pub looked: usize,
    /// How many were too large.
    pub large: usize,
    /// How many files and folders could not be read.
    pub unread: usize,
    /// Why it ended.
    pub end: End,
}

/// What reading a closed file gave.
enum Closed {
    /// Its text.
    Text(String),
    /// It is not text.
    NotText,
    /// It is too large.
    Large,
}

/// The place of a path in the results: folder by folder, in any case.
fn order(path: &Path) -> Vec<String> {
    path_key(path).to_lowercase().split('/').map(str::to_string).collect()
}

/// Reads a file that is not open, in the encoding it would open in when nothing declares one.
fn read(path: &Path) -> std::io::Result<Closed> {
    let mut file = std::fs::File::open(path)?;
    let mut bytes = Vec::new();
    file.by_ref().take(LOOKED_AT as u64).read_to_end(&mut bytes)?;
    // A picture or a program is left out for what it is, however large.
    if !is_text(&bytes) {
        return Ok(Closed::NotText);
    }
    if file.metadata()?.len() > LARGEST {
        return Ok(Closed::Large);
    }
    file.read_to_end(&mut bytes)?;
    Ok(Closed::Text(decode(&bytes, choose_encoding(&bytes, assumed(path))).0))
}

/// Whether an entry of the walk is a file, or a link to one. Links to folders are not followed.
fn is_file(entry: &DirEntry) -> bool {
    let Some(kind) = entry.file_type() else { return false };
    kind.is_file() || kind.is_symlink() && entry.path().is_file()
}

/// A walk over what is in `folder`, in the order of the names, without hidden files and what a `.gitignore` names.
fn walk_of(folder: &Path) -> WalkBuilder {
    let mut walk = WalkBuilder::new(folder);
    walk.hidden(true)
        .git_ignore(true)
        .require_git(false)
        .parents(false)
        .git_global(false)
        .git_exclude(false)
        .ignore(false)
        // As Git does on these systems.
        .ignore_case_insensitive(cfg!(any(windows, target_os = "macos")))
        .follow_links(false)
        .sort_by_file_name(|a, b| {
            let lower = |name: &std::ffi::OsStr| name.to_string_lossy().to_lowercase();
            match lower(a).cmp(&lower(b)) {
                Ordering::Equal => a.cmp(b),
                other => other,
            }
        });
    walk
}

/// The files of a folder that a search looks in, those that are no text too, up to `most`, and whether there are more.
/// What cannot be read is left out.
pub fn files_in(folder: &Path, most: usize) -> (Vec<PathBuf>, bool) {
    let entries = walk_of(folder).build().flatten();
    let files = entries.filter(is_file).map(DirEntry::into_path);
    let mut files: Vec<PathBuf> = files.take(most + 1).collect();
    let more = files.len() > most;
    files.truncate(most);
    (files, more)
}

/// Looks for `finder` in `scope`, until it is done or stopped.
pub fn search(finder: &Finder, scope: &Scope, progress: &Progress) -> Found {
    let is_in = |open: &&OpenText| scope.only.as_ref().is_none_or(|only| contains(only, &open.path));
    let open = scope.open.iter().filter(is_in);
    let mut open: Vec<(Vec<String>, &OpenText)> = open.map(|open| (order(&open.path), open)).collect();
    open.sort_by(|(a, _), (b, _)| a.cmp(b));
    let mut searching = Searching {
        finder,
        progress,
        open: open.into_iter().peekable(),
        found: Found::default(),
        lines: 0,
    };
    if let Some(folder) = &scope.folder {
        searching.walk(folder, scope.only.as_deref());
    }
    searching.open_before(None);
    let mut found = searching.found;
    found.looked = progress.looked.load(Atomic::Relaxed);
    found
}

/// A search under way.
struct Searching<'a, I: Iterator<Item = (Vec<String>, &'a OpenText)>> {
    finder: &'a Finder,
    progress: &'a Progress,
    /// The open files still to be searched, in the order of the results.
    open: Peekable<I>,
    found: Found,
    lines: usize,
}

impl<'a, I: Iterator<Item = (Vec<String>, &'a OpenText)>> Searching<'a, I> {
    /// Whether the search is to end here.
    fn ends(&mut self) -> bool {
        if self.found.end == End::Whole && self.progress.stop.load(Atomic::Relaxed) {
            self.found.end = End::Stopped;
        }
        self.found.end != End::Whole
    }

    /// Searches the files of `folder`, and the open ones between them.
    fn walk(&mut self, folder: &Path, only: Option<&Path>) {
        let mut walk = walk_of(folder);
        if let Some(only) = only.map(Path::to_path_buf) {
            walk.filter_entry(move |entry| {
                let path = entry.path();
                contains(&only, path) || contains(path, &only) || same_path(path, &only)
            });
        }
        for entry in walk.build() {
            if self.ends() {
                return;
            }
            let Ok(entry) = entry else {
                self.found.unread += 1;
                continue;
            };
            let path = entry.path();
            if !is_file(&entry) || self.open_before(Some(path)) {
                continue;
            }
            if self.ends() {
                return;
            }
            match read(path) {
                Ok(Closed::Text(text)) => self.look_in(path, &text),
                Ok(Closed::NotText) => {}
                Ok(Closed::Large) => self.found.large += 1,
                Err(_) => self.found.unread += 1,
            }
        }
    }

    /// Searches the open files that come before `path`, or all that are left. The answer is whether `path` is open and
    /// was searched too.
    fn open_before(&mut self, path: Option<&Path>) -> bool {
        let until = path.map(order);
        while !self.ends()
            && let Some((_, open)) = self
                .open
                .next_if(|(key, _)| until.as_ref().is_none_or(|until| key <= until))
        {
            self.look_in(&open.path, &open.text);
            if path.is_some_and(|path| same_path(path, &open.path)) {
                return true;
            }
        }
        false
    }

    /// Notes the lines of a text that match.
    fn look_in(&mut self, path: &Path, text: &str) {
        self.progress.looked.fetch_add(1, Atomic::Relaxed);
        let mut lines = lines(text, &self.finder.matches(text));
        if lines.is_empty() {
            return;
        }
        lines.truncate(MOST_LINES - self.lines);
        self.lines += lines.len();
        self.found.files.push(FoundFile {
            path: path.to_path_buf(),
            lines,
        });
        if self.lines == MOST_LINES {
            self.found.end = End::Full;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::name_of;
    use crate::folder::Locked;
    use crate::window_tests::Scratch;

    /// A search for `text` in any case.
    fn query(text: &str) -> Query {
        Query {
            text: text.into(),
            match_case: false,
            whole_word: false,
        }
    }

    /// The matches of a query in a text.
    fn matched<'a>(query: &Query, text: &'a str) -> Vec<&'a str> {
        let ranges = Finder::new(query).unwrap().matches(text);
        ranges.into_iter().map(|range| &text[range]).collect()
    }

    /// The lines of `text` that hold `needle`.
    fn lines_with(needle: &str, text: &str) -> Vec<Line> {
        lines(text, &Finder::new(&query(needle)).unwrap().matches(text))
    }

    /// Writes files under the folder, making the folders they are in.
    fn write(folder: &Path, files: &[(&str, &[u8])]) {
        for (name, content) in files {
            let path = folder.join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, content).unwrap();
        }
    }

    /// The whole folder, with these files open.
    fn scope(folder: &Path, open: &[(&str, &str)]) -> Scope {
        let open = open.iter().map(|(name, text)| OpenText {
            path: folder.join(name),
            text: text.to_string().into(),
        });
        Scope {
            folder: Some(folder.to_path_buf()),
            only: None,
            open: open.collect(),
        }
    }

    /// Searches for `supply`.
    fn supply(scope: &Scope) -> Found {
        search(&Finder::new(&query("supply")).unwrap(), scope, &Progress::default())
    }

    /// The names of the files found.
    fn names(found: &Found) -> Vec<String> {
        found.files.iter().map(|file| name_of(&file.path)).collect()
    }

    #[test]
    fn the_case_counts_when_asked_to() {
        let text = "Supply supply SUPPLY É é";
        assert_eq!(matched(&query("supply"), text), ["Supply", "supply", "SUPPLY"]);
        assert_eq!(matched(&query("é"), text), ["É", "é"]);
        let exact = Query {
            match_case: true,
            ..query("supply")
        };
        assert_eq!(matched(&exact, text), ["supply"]);
        assert!(Finder::new(&query("")).is_none());
    }

    #[test]
    fn the_text_is_found_as_typed() {
        assert_eq!(matched(&query("a(i).b$"), "a(i).b$ aXi).b$"), ["a(i).b$"]);
        assert_eq!(matched(&query(" x "), "x  x x"), [" x "]);
        assert_eq!(matched(&query("aa"), "aaaaa"), ["aa", "aa"]);
        assert!(matched(&query("a b"), "a\nb").is_empty(), "not over the end of a line");
    }

    #[test]
    fn whole_words_have_no_letter_digit_or_underscore_beside_them() {
        let whole = |text: &str| Query {
            whole_word: true,
            ..query(text)
        };
        let text = "army.strength MoveArmy army2 army_b (army) éarmy army$";
        assert_eq!(matched(&whole("army"), text).len(), 3);
        // The first place is part of a word, and the second starts inside it.
        assert_eq!(matched(&whole("a a"), "ba a a"), ["a a"]);
        assert_eq!(matched(&whole("é é"), "xé é é"), ["é é"]);
    }

    #[test]
    fn a_line_has_all_its_matches_with_utf_16_columns() {
        let found = lines_with("b", "a\n  \u{1F389} b é b\n\nb");
        assert_eq!(found.len(), 2);
        assert_eq!((found[0].number, found[1].number), (1, 3));
        assert_eq!(found[0].columns, [5..6, 9..10]);
        assert_eq!(found[0].text, "\u{1F389} b é b");
        let marked = found[0].marks.iter().map(|mark| &found[0].text[mark.clone()]);
        assert_eq!(marked.collect::<Vec<_>>(), ["b", "b"]);
        assert_eq!(found[1].columns, std::slice::from_ref(&(0..1)));
    }

    #[test]
    fn a_long_line_is_cut_around_its_first_match() {
        let text = format!("{}supply{}supply", "é".repeat(500), "x".repeat(500));
        let found = lines_with("supply", &text);
        assert_eq!(found[0].columns.len(), 2);
        assert_eq!(found[0].text.chars().count(), SHOWN + 2);
        assert_eq!(found[0].marks.len(), 1);
        assert_eq!(&found[0].text[found[0].marks[0].clone()], "supply");
        assert_eq!(found[0].text.find("supply").unwrap(), "…".len() + BEFORE * "é".len());
        // Spaces that are looked for are not cut off with the indent, and a tab is drawn as a space.
        let found = lines_with("  x", "\t  x\ty\n");
        assert_eq!(found[0].text, "  x y");
        assert_eq!(found[0].marks, std::slice::from_ref(&(0..3)));
    }

    #[test]
    fn files_are_in_the_order_of_their_paths() {
        let scratch = Scratch::new();
        let text = b"supply\n";
        write(
            &scratch.0,
            &[
                ("b.bm", text),
                ("Cws.bas", text),
                ("a/z.bm", text),
                ("a.bas", text),
                ("empty.bas", b""),
            ],
        );
        // One of the open files is on disk, one is not any more, and one is elsewhere.
        let mut scope = scope(&scratch.0, &[("b.bm", "1\nSUPPLY"), ("a/gone.bm", "supply")]);
        scope.open.push(OpenText {
            path: scratch.0.join("../zz-elsewhere.bas"),
            text: "supply".into(),
        });
        let found = supply(&scope);
        assert_eq!(
            names(&found),
            ["gone.bm", "z.bm", "a.bas", "b.bm", "Cws.bas", "zz-elsewhere.bas"]
        );
        assert_eq!(found.files[3].lines[0].number, 1, "the text in the window");
        assert_eq!((found.looked, found.end), (7, End::Whole));
    }

    #[test]
    fn a_file_is_read_in_the_encoding_it_opens_in() {
        let scratch = Scratch::new();
        write(
            &scratch.0,
            &[
                ("old.bas", &[0xC9, 0xCD, 0xBB]),
                ("new.bas", "╔═╗".as_bytes()),
                ("crlf.txt", b"a\r\nsupply\r\n"),
            ],
        );
        let boxes = Finder::new(&query("╔═╗")).unwrap();
        let found = search(&boxes, &scope(&scratch.0, &[]), &Progress::default());
        assert_eq!(names(&found), ["new.bas", "old.bas"]);
        assert_eq!(supply(&scope(&scratch.0, &[])).files[0].lines[0].text, "supply");
    }

    #[test]
    fn what_a_gitignore_names_is_left_out() {
        let scratch = Scratch::new();
        let text = b"supply\n";
        write(
            &scratch.0,
            &[
                // This one is above the folder searched, and does not count.
                (".gitignore", b"*.bas\n"),
                ("cws/.gitignore", b"build/\ntests/out/\n"),
                ("cws/cws.bas", text),
                ("cws/build/cws.bas", text),
                ("cws/tests/rules.bas", text),
                ("cws/tests/out/copy.bas", text),
                ("cws/tests/deep/.gitignore", b"*.log\n"),
                ("cws/tests/deep/a.log", text),
                ("cws/tests/deep/b.txt", text),
                ("cws/.hidden/x.bas", text),
                ("cws/.ignore", b"cws.bas\n"),
            ],
        );
        let cws = scratch.0.join("cws");
        let mut scope = scope(&cws, &[]);
        assert_eq!(names(&supply(&scope)), ["cws.bas", "b.txt", "rules.bas"]);
        // A Git repository changes nothing.
        std::fs::create_dir(cws.join(".git")).unwrap();
        assert_eq!(names(&supply(&scope)), ["cws.bas", "b.txt", "rules.bas"]);
        scope.only = Some(cws.join("tests"));
        assert_eq!(names(&supply(&scope)), ["b.txt", "rules.bas"]);
        // An open file is searched all the same, if it is in that folder.
        for name in ["tests/out/copy.bas", "build/cws.bas"] {
            scope.open.push(OpenText {
                path: cws.join(name),
                text: "supply".into(),
            });
        }
        assert_eq!(names(&supply(&scope)), ["b.txt", "copy.bas", "rules.bas"]);
    }

    #[test]
    fn the_files_of_a_folder_end_at_the_most() {
        let scratch = Scratch::new();
        write(&scratch.0, &[("a.bas", b""), ("b/c.bas", b""), ("d.bas", b"")]);
        let in_folder = |most| {
            let (files, more) = files_in(&scratch.0, most);
            (files.iter().map(|path| name_of(path)).collect::<Vec<_>>(), more)
        };
        assert_eq!(in_folder(2), (vec!["a.bas".into(), "c.bas".into()], true));
        assert_eq!(in_folder(3).0.len(), 3);
        assert!(!in_folder(3).1);
    }

    #[test]
    fn what_was_not_searched_is_counted() {
        let scratch = Scratch::new();
        let large = [b"supply\n".to_vec(), vec![b'x'; LARGEST as usize]].concat();
        let program = [&b"\0"[..], &large[..]].concat();
        write(
            &scratch.0,
            &[
                ("picture.png", b"\x89PNG\0supply"),
                ("large.exe", &program),
                ("large.txt", &large),
                ("a.bas", b"supply"),
            ],
        );
        let locked = Locked::new(scratch.0.join("locked"));
        let found = supply(&scope(&scratch.0, &[]));
        assert_eq!(names(&found), ["a.bas"]);
        assert_eq!((found.looked, found.large, found.unread), (1, 1, 1));
        drop(locked);
        let found = supply(&scope(&scratch.0.join("not there"), &[]));
        assert_eq!((found.looked, found.unread), (0, 1));
    }

    #[test]
    fn a_search_ends_at_the_most_lines() {
        let scratch = Scratch::new();
        let many = "supply supply\n".repeat(MOST_LINES - 1);
        write(
            &scratch.0,
            &[
                ("a.txt", many.as_bytes()),
                ("b.txt", b"supply\nsupply\n"),
                ("c.txt", b"supply\n"),
            ],
        );
        let found = supply(&scope(&scratch.0, &[]));
        assert_eq!(names(&found), ["a.txt", "b.txt"]);
        assert_eq!(found.files[1].lines.len(), 1);
        assert_eq!(found.end, End::Full);
    }

    #[test]
    fn a_stopped_search_looks_no_further() {
        let scratch = Scratch::new();
        write(&scratch.0, &[("a.txt", b"supply")]);
        let progress = Progress::default();
        progress.stop.store(true, Atomic::Relaxed);
        let finder = Finder::new(&query("supply")).unwrap();
        let found = search(&finder, &scope(&scratch.0, &[("b.txt", "supply")]), &progress);
        assert_eq!((found.files.len(), found.looked, found.end), (0, 0, End::Stopped));
    }

    #[test]
    fn with_no_folder_the_open_files_are_searched() {
        let open = scope(Path::new("/x"), &[("a.bas", "supply"), ("b.bas", "")]);
        let found = supply(&Scope { folder: None, ..open });
        assert_eq!((names(&found).len(), found.looked), (1, 2));
    }

    /// How long a search of the folder in `QB64RUST_IDE_TIME` takes (task 4.3). Run it with `cargo test --release
    /// how_long -- --ignored --nocapture`.
    #[test]
    #[ignore = "it measures"]
    fn how_long_a_search_takes() {
        let folder = PathBuf::from(std::env::var_os("QB64RUST_IDE_TIME").expect("the folder to search"));
        for text in ["supply", "supply", "e", "no such text"] {
            let finder = Finder::new(&query(text)).unwrap();
            let started = std::time::Instant::now();
            let found = search(&finder, &scope(&folder, &[]), &Progress::default());
            println!(
                "{text:?}: {:?}, {} files looked in, {} with it, {} too large, {:?}",
                started.elapsed(),
                found.looked,
                found.files.len(),
                found.large,
                found.end
            );
        }
    }
}
