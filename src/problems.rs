//! The errors and warnings that the language server reports, file by file, for the files that are not open too (design
//! D11 of the OpenSpec change `window-and-files`). Nothing here knows about the window.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use lsp_types::{Diagnostic, DiagnosticSeverity};

use crate::files::{moved, path_key};

/// What is wrong in one file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problems {
    /// The file.
    pub path: PathBuf,
    /// How many errors it has.
    pub errors: usize,
    /// How many warnings it has.
    pub warnings: usize,
    /// The line and the column of its first error, from 0, the column in UTF-16 units.
    pub first: Option<(u32, u32)>,
}

/// The files with errors or warnings, by their [`path_key`].
#[derive(Debug, Default)]
pub struct AllProblems {
    files: BTreeMap<String, Problems>,
}

impl AllProblems {
    /// Takes in what the server says about a file, which counts in place of what it said before.
    pub fn found(&mut self, path: &Path, diagnostics: &[Diagnostic]) {
        let of = |severity| diagnostics.iter().filter(move |d| d.severity == Some(severity));
        let place = |d: &Diagnostic| (d.range.start.line, d.range.start.character);
        let problems = Problems {
            path: path.to_path_buf(),
            errors: of(DiagnosticSeverity::ERROR).count(),
            warnings: of(DiagnosticSeverity::WARNING).count(),
            first: of(DiagnosticSeverity::ERROR).map(place).min(),
        };
        if problems.errors + problems.warnings == 0 {
            self.files.remove(&path_key(path));
        } else {
            self.files.insert(path_key(path), problems);
        }
    }

    /// Forgets what was said about the file or the folder `path`, which is gone from there. The server says it again for
    /// the new place.
    pub fn gone(&mut self, path: &Path) {
        self.files.retain(|_, file| moved(&file.path, path, path).is_none());
    }

    /// How many errors and how many warnings there are in all files.
    pub fn counts(&self) -> (usize, usize) {
        let add = |sum: (usize, usize), file: &Problems| (sum.0 + file.errors, sum.1 + file.warnings);
        self.files.values().fold((0, 0), add)
    }

    /// The files with errors, by their [`path_key`], each with how many it has.
    pub fn errors(&self) -> impl Iterator<Item = (&str, usize)> {
        let files = self.files.iter().map(|(key, file)| (key.as_str(), file.errors));
        files.filter(|(_, errors)| *errors > 0)
    }

    /// The file and the place of the first error: in `front` when that has one, else in the first file by name.
    pub fn first(&self, front: &Path) -> Option<(PathBuf, (u32, u32))> {
        let place = |file: &Problems| Some((file.path.clone(), file.first?));
        let in_front = self.files.get(&path_key(front)).and_then(place);
        in_front.or_else(|| self.files.values().find_map(place))
    }
}

#[cfg(test)]
mod tests {
    use lsp_types::{Position, Range};

    use super::*;

    /// A diagnostic at a line and a column.
    fn at(line: u32, column: u32, severity: DiagnosticSeverity) -> Diagnostic {
        let place = Position::new(line, column);
        Diagnostic {
            range: Range::new(place, place),
            severity: Some(severity),
            ..Diagnostic::default()
        }
    }

    #[test]
    fn the_counts_are_of_all_files_and_an_empty_list_takes_a_file_away() {
        let mut all = AllProblems::default();
        let (error, warning) = (DiagnosticSeverity::ERROR, DiagnosticSeverity::WARNING);
        all.found(
            Path::new("b.bm"),
            &[at(7, 1, error), at(3, 2, error), at(1, 0, warning)],
        );
        all.found(Path::new("a.bas"), &[at(9, 0, error)]);
        all.found(Path::new("c.bas"), &[at(0, 0, warning)]);
        assert_eq!(all.counts(), (3, 2));
        assert_eq!(all.first(Path::new("b.bm")), Some(("b.bm".into(), (3, 2))));
        assert_eq!(all.first(Path::new("c.bas")), Some(("a.bas".into(), (9, 0))));
        all.found(Path::new("a.bas"), &[]);
        all.found(Path::new("b.bm"), &[]);
        assert_eq!((all.counts(), all.first(Path::new("b.bm"))), ((0, 1), None));
    }
}
