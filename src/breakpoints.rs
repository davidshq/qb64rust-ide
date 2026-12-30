//! The breakpoints of all files: how they move with their lines, and how they are kept in `breakpoints.json` in the IDE's
//! data folder (design D7 to D9 of the OpenSpec change `debugger`). Nothing here knows about the window.
//!
//! Lines are counted from 0, but from 1 in the file.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use similar::{Algorithm, DiffOp, capture_diff_slices_deadline};

use crate::files::{moved, same_path, write_whole};

/// The most files whose breakpoints are kept; the longest unchanged go first.
const FILES: usize = 200;

/// How long the lines that two texts share are looked for. After that the rest counts as replaced.
const PATIENCE: Duration = Duration::from_millis(200);

/// Where a line of an old text is in a new one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Moved {
    /// The line; for one that is gone, the nearest above it.
    pub line: u32,
    /// Whether the line is gone.
    pub gone: bool,
}

/// How the lines of an old text and a new one belong together (design D7).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineMap(Vec<DiffOp>);

impl LineMap {
    /// Compares two texts.
    pub fn new(old: &str, new: &str) -> Self {
        if old == new {
            return Self(Vec::new());
        }
        let old: Vec<&str> = old.split('\n').collect();
        let new: Vec<&str> = new.split('\n').collect();
        let deadline = Instant::now().checked_add(PATIENCE);
        Self(capture_diff_slices_deadline(Algorithm::Myers, &old, &new, deadline))
    }

    /// Where the old text's line `line` is in the new one. A line that was changed is the same line; of lines that were
    /// joined, the first is.
    pub fn find(&self, line: u32) -> Moved {
        let at = line as usize;
        let to = |line: usize| u32::try_from(line).unwrap_or(u32::MAX);
        let kept = |line: usize| Moved {
            line: to(line),
            gone: false,
        };
        let gone = |next: usize| Moved {
            line: to(next.saturating_sub(1)),
            gone: true,
        };
        let Some(part) = self.0.iter().find(|part| part.old_range().contains(&at)) else {
            // The texts are the same, or it is past the end of the old one.
            return kept(at);
        };
        let (old, new) = (part.old_range(), part.new_range());
        let line = new.start + (at - old.start);
        if line < new.end { kept(line) } else { gone(new.end) }
    }
}

/// A breakpoint.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mark {
    /// Its line.
    pub line: u32,
    /// Whether the program that runs does not have it.
    pub hollow: bool,
    /// The number the debugger gave it.
    pub number: Option<i64>,
}

/// A file with its breakpoints, in the order of their lines.
#[derive(Debug, Clone)]
struct Marked {
    path: PathBuf,
    /// Whether the user chose that path. The breakpoints of a program never saved are not written.
    named: bool,
    marks: Vec<Mark>,
    /// Whether they are other ones than in `breakpoints.json`.
    changed: bool,
}

/// A file with the lines of its breakpoints, as in `breakpoints.json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Entry {
    path: PathBuf,
    lines: Vec<u32>,
}

/// The breakpoints of all files.
pub struct Breakpoints {
    file: PathBuf,
    files: Vec<Marked>,
}

impl Breakpoints {
    /// The breakpoints kept in the data folder `data`.
    pub fn new(data: &Path) -> Self {
        let file = data.join("breakpoints.json");
        let files = Self::read(&file).into_iter().map(|entry| {
            let lines = entry.lines.iter().filter_map(|line| line.checked_sub(1));
            let mut marked = Marked {
                path: entry.path,
                named: true,
                marks: lines.map(new_mark).collect(),
                changed: false,
            };
            marked.tidy();
            marked
        });
        Self {
            files: files.collect(),
            file,
        }
    }

    /// What the file holds. One that cannot be read holds nothing, which only costs the breakpoints.
    fn read(file: &Path) -> Vec<Entry> {
        let text = std::fs::read_to_string(file).unwrap_or_default();
        serde_json::from_str(&text).unwrap_or_default()
    }

    /// Writes those of the saved files. The other files in `breakpoints.json` stay as another IDE left them.
    pub fn keep(&mut self) -> std::io::Result<()> {
        if !self.files.iter().any(|file| file.changed && file.named) {
            return Ok(());
        }
        let mut entries = Self::read(&self.file);
        for file in self.files.iter().filter(|file| file.changed && file.named) {
            entries.retain(|entry| !same_path(&entry.path, &file.path));
            if !file.marks.is_empty() {
                let lines = file.marks.iter().map(|mark| mark.line + 1).collect();
                let path = file.path.clone();
                entries.insert(0, Entry { path, lines });
            }
        }
        entries.truncate(FILES);
        write_whole(&self.file, serde_json::to_string_pretty(&entries)?.as_bytes())?;
        for file in &mut self.files {
            file.changed = false;
        }
        self.files.retain(|file| !file.marks.is_empty());
        Ok(())
    }

    /// The breakpoints of `path`, in the order of their lines.
    pub fn of(&self, path: &Path) -> &[Mark] {
        let file = self.files.iter().find(|file| same_path(&file.path, path));
        file.map_or(&[], |file| &file.marks)
    }

    /// The files that have breakpoints.
    pub fn files(&self) -> impl Iterator<Item = (&Path, &[Mark])> {
        let with_marks = self.files.iter().filter(|file| !file.marks.is_empty());
        with_marks.map(|file| (file.path.as_path(), file.marks.as_slice()))
    }

    /// The entry of `path`, made when there is none.
    fn entry(&mut self, path: &Path, named: bool) -> &mut Marked {
        let found = self.files.iter().position(|file| same_path(&file.path, path));
        let ix = found.unwrap_or_else(|| {
            self.files.push(Marked {
                path: path.to_path_buf(),
                named,
                marks: Vec::new(),
                changed: false,
            });
            self.files.len() - 1
        });
        &mut self.files[ix]
    }

    /// Sets a breakpoint on a line, or removes the one that is there. The answer is whether there is one now.
    pub fn toggle(&mut self, path: &Path, named: bool, line: u32) -> bool {
        if self.remove(path, line) {
            return false;
        }
        let file = self.entry(path, named);
        file.marks.push(new_mark(line));
        file.changed = true;
        file.tidy();
        true
    }

    /// Removes the breakpoint of a line; says whether there was one.
    pub fn remove(&mut self, path: &Path, line: u32) -> bool {
        let Some(file) = self.files.iter_mut().find(|file| same_path(&file.path, path)) else {
            return false;
        };
        let before = file.marks.len();
        file.marks.retain(|mark| mark.line != line);
        let removed = file.marks.len() < before;
        file.changed |= removed;
        removed
    }

    /// Removes all of them.
    pub fn remove_all(&mut self) {
        for file in &mut self.files {
            file.changed |= !file.marks.is_empty();
            file.marks.clear();
        }
    }

    /// Changes the breakpoints of `path` one by one; one for which there is no answer is removed.
    fn change(&mut self, path: &Path, new: impl Fn(Mark) -> Option<Mark>) {
        let Some(file) = self.files.iter_mut().find(|file| same_path(&file.path, path)) else {
            return;
        };
        let before: Vec<u32> = file.marks.iter().map(|mark| mark.line).collect();
        file.marks = file.marks.iter().copied().filter_map(new).collect();
        file.tidy();
        file.changed |= !file.marks.iter().map(|mark| mark.line).eq(before);
    }

    /// The text of `path` changed: each breakpoint goes with its line, and that of a line that is gone is removed
    /// (design D8).
    pub fn text_changed(&mut self, path: &Path, old: &str, new: &str) {
        if self.of(path).is_empty() || old == new {
            return;
        }
        let lines = LineMap::new(old, new);
        self.change(path, |mark| {
            let Moved { line, gone } = lines.find(mark.line);
            (!gone).then_some(Mark { line, ..mark })
        });
    }

    /// The file `path` has `lines` lines: a breakpoint past its end is removed.
    pub fn clip(&mut self, path: &Path, lines: usize) {
        self.change(path, |mark| ((mark.line as usize) < lines).then_some(mark));
    }

    /// Save As: the file `to` gets the breakpoints of `from`, whose own stay when it `stays`.
    pub fn saved_as(&mut self, from: &Path, to: &Path, stays: bool) {
        // The debugger's numbers are those of the old file's.
        let marks = self.of(from).iter().map(|mark| Mark { number: None, ..*mark });
        let marks: Vec<_> = marks.collect();
        if !stays {
            self.files.retain(|file| !same_path(&file.path, from));
        }
        let file = self.entry(to, true);
        file.changed |= !marks.is_empty() || !file.marks.is_empty();
        file.marks = marks;
        file.named = true;
    }

    /// The file or the folder `old` was renamed to `new`. Gives the files with breakpoints that have another path now,
    /// each with its old one.
    pub fn renamed(&mut self, old: &Path, new: &Path) -> Vec<(PathBuf, PathBuf)> {
        let to = |file: &Marked| Some((file.path.clone(), moved(&file.path, old, new)?));
        let moves: Vec<(PathBuf, PathBuf)> = self.files.iter().filter_map(to).collect();
        for (from, to) in &moves {
            if same_path(from, to) {
                // Only the letter case differs.
                let file = self.entry(from, true);
                file.path.clone_from(to);
                file.changed = true;
                continue;
            }
            self.saved_as(from, to, true);
            let file = self.entry(from, true);
            file.changed |= !file.marks.is_empty();
            file.marks.clear();
        }
        moves
    }

    /// Forgets a program that was never saved.
    pub fn forget(&mut self, path: &Path) {
        self.files.retain(|file| file.named || !same_path(&file.path, path));
    }

    /// Notes what the debugger said about the breakpoints of `path`: for each line that was asked for, the line it is
    /// on, the debugger's number, and whether the program has it.
    pub fn answered(&mut self, path: &Path, asked: &[(u32, Mark)]) {
        self.change(path, |mark| {
            let answer = asked.iter().find(|(line, _)| *line == mark.line);
            Some(answer.map_or(mark, |(_, answer)| *answer))
        });
    }

    /// The breakpoint that has this number at the debugger, and its file.
    pub fn numbered(&self, number: i64) -> Option<(PathBuf, Mark)> {
        self.files.iter().find_map(|file| {
            let mark = file.marks.iter().find(|mark| mark.number == Some(number))?;
            Some((file.path.clone(), *mark))
        })
    }

    /// Shows the breakpoints of `path` as ones that the program does not have.
    pub fn hollow_in(&mut self, path: &Path) {
        self.change(path, |mark| Some(Mark { hollow: true, ..mark }));
    }

    /// Shows the breakpoints of the files for which `which` holds as ones that the program does not have.
    pub fn hollow(&mut self, which: impl Fn(&Path) -> bool) {
        for file in &mut self.files {
            let hollow = which(&file.path);
            for mark in &mut file.marks {
                mark.hollow = hollow;
                mark.number = None;
            }
        }
    }
}

/// A breakpoint on a line, which nothing is known about.
fn new_mark(line: u32) -> Mark {
    Mark {
        line,
        hollow: false,
        number: None,
    }
}

impl Marked {
    /// Puts the breakpoints in order, one for each line.
    fn tidy(&mut self) {
        self.marks.sort_by_key(|mark| mark.line);
        self.marks.dedup_by_key(|mark| mark.line);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::window_tests::Scratch;

    #[test]
    fn breakpoints_follow_a_renamed_folder() {
        let scratch = Scratch::new();
        let mut breakpoints = Breakpoints::new(&scratch.0);
        breakpoints.toggle(Path::new("rules/a.bm"), true, 4);
        breakpoints.toggle(Path::new("a.bas"), true, 1);
        breakpoints.keep().unwrap();
        breakpoints.renamed(Path::new("rules"), Path::new("law"));
        breakpoints.keep().unwrap();
        let again = Breakpoints::new(&scratch.0);
        assert!(again.of(Path::new("rules/a.bm")).is_empty());
        assert_eq!(again.of(Path::new("law/a.bm"))[0].line, 4);
        assert_eq!(lines(&again), [1]);
    }

    /// The line and whether it is gone, for each line of `old`.
    fn moves(old: &str, new: &str) -> Vec<(u32, bool)> {
        let map = LineMap::new(old, new);
        let lines = u32::try_from(old.split('\n').count()).unwrap();
        let moved = (0..lines).map(|line| map.find(line));
        moved.map(|moved| (moved.line, moved.gone)).collect()
    }

    /// The lines of the breakpoints of `a.bas`.
    fn lines(breakpoints: &Breakpoints) -> Vec<u32> {
        let marks = breakpoints.of(Path::new("a.bas"));
        marks.iter().map(|mark| mark.line).collect()
    }

    /// Breakpoints of `a.bas` on these lines, in a folder of their own.
    fn with(scratch: &Scratch, lines: &[u32]) -> Breakpoints {
        let mut breakpoints = Breakpoints::new(&scratch.0);
        for line in lines {
            assert!(breakpoints.toggle(Path::new("a.bas"), true, *line));
        }
        breakpoints
    }

    #[test]
    fn a_line_added_above_pushes_the_others_down() {
        assert_eq!(moves("a\nb", "x\na\nb"), [(1, false), (2, false)]);
        assert_eq!(moves("a\nb", "a\n\nb"), [(0, false), (2, false)]);
    }

    #[test]
    fn a_line_that_is_changed_or_split_is_the_same_line() {
        assert_eq!(moves("a\nb\nc", "a\nb2\nc"), [(0, false), (1, false), (2, false)]);
        assert_eq!(moves("a\nbig\nc", "a\nb\nig\nc"), [(0, false), (1, false), (3, false)]);
    }

    #[test]
    fn a_deleted_line_is_gone_and_so_is_the_second_of_two_joined() {
        assert_eq!(moves("a\nb\nc", "a\nc"), [(0, false), (0, true), (1, false)]);
        assert_eq!(moves("a\nb\nc", "ab\nc"), [(0, false), (0, true), (1, false)]);
        assert_eq!(moves("a\nb", "b"), [(0, true), (0, false)]);
    }

    #[test]
    fn a_breakpoint_goes_with_its_line_and_undo_brings_the_line_back_to_it() {
        let scratch = Scratch::new();
        let mut breakpoints = with(&scratch, &[1, 2]);
        let path = Path::new("a.bas");
        breakpoints.text_changed(path, "a\nb\nc", "x\na\nb\nc");
        assert_eq!(lines(&breakpoints), [2, 3]);
        breakpoints.text_changed(path, "x\na\nb\nc", "a\nb\nc");
        assert_eq!(lines(&breakpoints), [1, 2]);
        breakpoints.text_changed(path, "a\nb\nc", "a\nc");
        assert_eq!(lines(&breakpoints), [1], "the deleted line took its breakpoint along");
    }

    #[test]
    fn those_of_saved_files_are_kept() {
        let scratch = Scratch::new();
        let mut breakpoints = with(&scratch, &[4, 0, 2]);
        breakpoints.toggle(Path::new("untitled1.bas"), false, 1);
        breakpoints.keep().unwrap();

        // Another IDE sets one in another file meanwhile, and this one goes on.
        let mut other = Breakpoints::new(&scratch.0);
        assert_eq!(lines(&other), [0, 2, 4]);
        assert!(other.of(Path::new("untitled1.bas")).is_empty());
        other.toggle(Path::new("b.bas"), true, 7);
        other.keep().unwrap();
        assert!(!breakpoints.toggle(Path::new("a.bas"), true, 2));
        breakpoints.keep().unwrap();

        let mut again = Breakpoints::new(&scratch.0);
        assert_eq!(lines(&again), [0, 4]);
        assert_eq!(again.of(Path::new("b.bas")).len(), 1);
        again.remove_all();
        again.keep().unwrap();
        assert_eq!(Breakpoints::new(&scratch.0).files().count(), 0);
    }

    #[test]
    fn a_file_that_became_shorter_loses_those_past_its_end() {
        let scratch = Scratch::new();
        let mut breakpoints = with(&scratch, &[0, 2, 4]);
        breakpoints.clip(Path::new("a.bas"), 3);
        assert_eq!(lines(&breakpoints), [0, 2]);
    }

    #[test]
    fn a_damaged_file_holds_none() {
        let scratch = Scratch::new();
        for text in ["", "{", "[{\"path\": 3}]", "[{\"path\": \"a.bas\", \"lines\": [-1]}]"] {
            std::fs::write(scratch.0.join("breakpoints.json"), text).unwrap();
            assert_eq!(Breakpoints::new(&scratch.0).files().count(), 0, "{text}");
        }
        let text = "[{\"path\": \"a.bas\", \"lines\": [3, 0, 1, 3]}]";
        std::fs::write(scratch.0.join("breakpoints.json"), text).unwrap();
        assert_eq!(lines(&Breakpoints::new(&scratch.0)), [0, 2]);
    }

    #[test]
    fn save_as_takes_them_along() {
        let scratch = Scratch::new();
        let mut breakpoints = Breakpoints::new(&scratch.0);
        let (from, to) = (Path::new("untitled1.bas"), Path::new("a.bas"));
        breakpoints.toggle(from, false, 3);
        breakpoints.saved_as(from, to, false);
        assert!(breakpoints.of(from).is_empty());
        breakpoints.keep().unwrap();
        assert_eq!(lines(&Breakpoints::new(&scratch.0)), [3]);
    }

    #[test]
    fn what_the_debugger_says_moves_and_empties_a_mark() {
        let scratch = Scratch::new();
        let mut breakpoints = with(&scratch, &[1, 5]);
        let path = Path::new("a.bas");
        let mark = |line, hollow, number| Mark {
            line,
            hollow,
            number: Some(number),
        };
        breakpoints.answered(path, &[(1, mark(3, false, 1)), (5, mark(5, true, 2))]);
        assert_eq!(breakpoints.of(path), [mark(3, false, 1), mark(5, true, 2)]);
        assert_eq!(breakpoints.numbered(2), Some((path.into(), mark(5, true, 2))));
        assert_eq!(breakpoints.numbered(3), None);
        breakpoints.hollow_in(path);
        assert_eq!(breakpoints.of(path)[0], mark(3, true, 1));
        breakpoints.hollow(|_| false);
        assert_eq!(breakpoints.of(path)[0], new_mark(3));
    }
}
