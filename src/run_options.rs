//! How each program is run: its command line, and whether its console is a window of its own (design D6 of the OpenSpec
//! change `run-commands`). They are kept in `programs.json` in the IDE's data folder, which all running IDEs share. Nothing
//! here knows about the window.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::files::{moved, same_path, write_whole};

/// The most programs whose options are kept; the longest unchanged go first.
const PROGRAMS: usize = 200;

/// How a program is run.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Options {
    /// What it gets as its command line, as typed.
    pub arguments: String,
    /// Whether its console is a window of its own, and not the Output tab.
    pub own_window: bool,
    /// Whether the debugger lets it run on where a runtime error happens.
    pub ignore_errors: bool,
    /// The names whose values are shown when it is stopped.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub watch: Vec<String>,
}

/// A program and its options.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Entry {
    path: PathBuf,
    #[serde(flatten)]
    options: Options,
}

/// The options of all programs.
pub struct RunOptions {
    file: PathBuf,
    /// Those in the file, as last read.
    named: Vec<Entry>,
    /// Those of programs never saved, which last as long as the IDE runs: their files are temporary.
    unnamed: Vec<Entry>,
}

/// The options of `path` in `entries`.
fn of(entries: &[Entry], path: &Path) -> Options {
    let found = entries.iter().find(|entry| same_path(&entry.path, path));
    found.map(|entry| entry.options.clone()).unwrap_or_default()
}

/// Puts the options of `path` first in `entries`; the usual ones need no entry.
fn put(entries: &mut Vec<Entry>, path: &Path, options: Options) {
    entries.retain(|entry| !same_path(&entry.path, path));
    if options != Options::default() {
        let path = path.to_path_buf();
        entries.insert(0, Entry { path, options });
    }
}

impl RunOptions {
    /// The options kept in the data folder `data`.
    pub fn new(data: &Path) -> Self {
        let file = data.join("programs.json");
        Self {
            named: Self::read(&file),
            file,
            unnamed: Vec::new(),
        }
    }

    /// What the file holds. One that cannot be read holds nothing, which only costs the options.
    fn read(file: &Path) -> Vec<Entry> {
        let text = std::fs::read_to_string(file).unwrap_or_default();
        serde_json::from_str(&text).unwrap_or_default()
    }

    /// The options of the program `path`; `named` is whether the user chose that path.
    pub fn get(&self, path: &Path, named: bool) -> Options {
        of(if named { &self.named } else { &self.unnamed }, path)
    }

    /// Sets the options of the program `path`.
    pub fn set(&mut self, path: &Path, named: bool, options: Options) -> std::io::Result<()> {
        if !named {
            put(&mut self.unnamed, path, options);
            return Ok(());
        }
        // Another IDE may have changed those of another program.
        self.named = Self::read(&self.file);
        put(&mut self.named, path, options);
        self.named.truncate(PROGRAMS);
        self.write()
    }

    /// Writes those of the saved programs.
    fn write(&self) -> std::io::Result<()> {
        write_whole(&self.file, serde_json::to_string_pretty(&self.named)?.as_bytes())
    }

    /// The file or the folder `old` was renamed to `new`: the options of the programs go along.
    pub fn renamed(&mut self, old: &Path, new: &Path) -> std::io::Result<()> {
        self.named = Self::read(&self.file);
        let to = |entry: &Entry| Some((entry.path.clone(), moved(&entry.path, old, new)?));
        let moves: Vec<(PathBuf, PathBuf)> = self.named.iter().filter_map(to).collect();
        if moves.is_empty() {
            return Ok(());
        }
        for (from, to) in moves {
            let options = of(&self.named, &from);
            put(&mut self.named, &from, Options::default());
            put(&mut self.named, &to, options);
        }
        self.write()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::window_tests::Scratch;

    /// Options with this command line.
    fn with(arguments: &str) -> Options {
        Options {
            arguments: arguments.into(),
            ..Options::default()
        }
    }

    #[test]
    fn a_saved_program_keeps_its_options_and_an_unsaved_one_does_not() {
        let scratch = Scratch::new();
        let mut options = RunOptions::new(&scratch.0);
        options.set(Path::new("a.bas"), true, with("1 2")).unwrap();
        options.set(Path::new("untitled1.bas"), false, with("x")).unwrap();
        assert_eq!(options.get(Path::new("untitled1.bas"), false), with("x"));

        let again = RunOptions::new(&scratch.0);
        assert_eq!(again.get(Path::new("a.bas"), true), with("1 2"));
        assert_eq!(again.get(Path::new("untitled1.bas"), false), Options::default());
    }

    #[test]
    fn options_follow_a_renamed_program() {
        let scratch = Scratch::new();
        let mut options = RunOptions::new(&scratch.0);
        options.set(Path::new("a.bas"), true, with("1")).unwrap();
        options.set(Path::new("b.bas"), true, with("2")).unwrap();
        options.renamed(Path::new("a.bas"), Path::new("c.bas")).unwrap();
        let again = RunOptions::new(&scratch.0);
        assert_eq!(again.get(Path::new("c.bas"), true), with("1"));
        assert_eq!(again.get(Path::new("a.bas"), true), Options::default());
        assert_eq!(again.get(Path::new("b.bas"), true), with("2"));
    }

    #[test]
    fn the_usual_options_take_no_room() {
        let scratch = Scratch::new();
        let mut options = RunOptions::new(&scratch.0);
        options.set(Path::new("a.bas"), true, with("1")).unwrap();
        options.set(Path::new("a.bas"), true, Options::default()).unwrap();
        assert!(options.named.is_empty());
    }
}
