//! What Git says about a folder: which files differ from the last commit, what it ignores, and the branch (design D12 of
//! the OpenSpec change `window-and-files`). Git is asked by running it, and is asked to change nothing. Nothing here
//! knows about the window.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::files::path_key;

/// How a file differs from the last commit. A later one counts more, for the folder around several.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Change {
    /// Git does not know it.
    Unknown,
    /// It is in no commit yet, and will be in the next one.
    Added,
    /// It is not as it was committed.
    Changed,
    /// A merge left two versions of it.
    Conflict,
}

impl Change {
    /// The letter at the right of its row.
    pub fn letter(self) -> &'static str {
        match self {
            Change::Unknown => "U",
            Change::Added => "A",
            Change::Changed => "M",
            Change::Conflict => "!",
        }
    }

    /// Reads the two letters that Git gives a file: how the next commit differs from the last one, and how the file
    /// differs from the next one.
    fn read(letters: &str) -> Option<Self> {
        match letters {
            "!!" => None,
            "??" => Some(Change::Unknown),
            "DD" | "AA" => Some(Change::Conflict),
            _ if letters.contains('U') => Some(Change::Conflict),
            // The last commit does not hold a new name either.
            _ if letters.contains(['A', 'R', 'C']) => Some(Change::Added),
            _ => Some(Change::Changed),
        }
    }
}

/// What Git says about a folder. Files and folders go by their [`path_key`].
#[derive(Debug, Default, PartialEq, Eq)]
pub struct GitState {
    /// The branch, or that there is none.
    pub branch: String,
    /// The files that differ, and each folder around one, with what counts most in it.
    changes: HashMap<String, Change>,
    /// What a `.gitignore` names. All in such a folder is ignored too.
    ignored: HashSet<String>,
}

/// The keys of `key` and the folders around it, from the inside.
fn around(key: &str) -> impl Iterator<Item = &str> {
    std::iter::successors(Some(key), |key| key.rfind('/').map(|end| &key[..end]))
}

impl GitState {
    /// Reads what `git status --porcelain=v1 -z --branch` prints for the repository `top`.
    fn read(top: &Path, printed: &str) -> Self {
        let mut state = Self::default();
        let top_key = path_key(top);
        let mut parts = printed.split('\0');
        while let Some(part) = parts.next() {
            let Some((letters, name)) = part.split_at_checked(2) else {
                continue;
            };
            let name = name.trim_start_matches(' ');
            if letters == "##" {
                state.branch = branch(name);
                continue;
            }
            // A new name is followed by the old one.
            if letters.contains(['R', 'C']) {
                parts.next();
            }
            let key = path_key(&top.join(name.trim_end_matches('/')));
            let Some(change) = Change::read(letters) else {
                state.ignored.insert(key);
                continue;
            };
            for (ix, key) in around(&key).take_while(|key| key.len() > top_key.len()).enumerate() {
                let old = state.changes.entry(key.to_string()).or_insert(change);
                // A file that was taken out of the next commit and is there still has two entries. The last one tells
                // what it is.
                *old = if ix == 0 { change } else { change.max(*old) };
            }
        }
        state
    }

    /// How a file differs from the last commit, or what counts most in a folder.
    pub fn change(&self, key: &str) -> Option<Change> {
        self.changes.get(key).copied()
    }

    /// Whether a `.gitignore` names a file or a folder around it.
    pub fn is_ignored(&self, key: &str) -> bool {
        !self.ignored.is_empty() && around(key).any(|key| self.ignored.contains(key))
    }
}

/// The branch in the first line of the status.
fn branch(line: &str) -> String {
    if line == "HEAD (no branch)" {
        return "no branch".into();
    }
    let line = line.strip_prefix("No commits yet on ").unwrap_or(line);
    // A branch's name holds no "..".
    line.split("...").next().unwrap_or(line).to_string()
}

/// The repository that a folder is in: the nearest one that holds a `.git`.
fn repository(folder: &Path) -> Option<PathBuf> {
    let found = folder.ancestors().find(|above| above.join(".git").exists());
    found.map(Path::to_path_buf)
}

/// Asks `git` about `folder`. `None` without Git, and outside a repository.
pub fn ask(git: &Path, folder: &Path) -> Option<GitState> {
    let top = repository(folder)?;
    let mut command = Command::new(git);
    command
        // The first keeps Git from writing to the repository, the second from starting the program that the repository
        // names in `core.fsmonitor`. Git still starts a filter that the repository names, as README.md says.
        .args(["--no-optional-locks", "-c", "core.fsmonitor=false", "-C"])
        .arg(folder)
        .args(["status", "--porcelain=v1", "-z", "--branch", "--untracked-files=all"])
        .args(["--ignored=matching", "--", "."])
        .stdin(Stdio::null())
        // A `.git` that is no repository does not make Git look in the folders above it.
        .env("GIT_CEILING_DIRECTORIES", top.parent().unwrap_or(&top));
    for name in ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE"] {
        command.env_remove(name);
    }
    crate::compiler::no_console_window(&mut command);
    let output = command.output().ok().filter(|output| output.status.success())?;
    Some(GitState::read(&top, &String::from_utf8_lossy(&output.stdout)))
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::window_tests::Scratch;

    /// Runs Git in a folder, with none of the user's own settings that would change what it does.
    pub fn git(folder: &Path, args: &[&str]) {
        let mut command = Command::new("git");
        command.arg("-C").arg(folder);
        for setting in [
            "user.name=Test",
            "user.email=test@example.com",
            "commit.gpgsign=false",
            "core.autocrlf=false",
            "core.hooksPath=none",
            "init.defaultBranch=main",
        ] {
            command.args(["-c", setting]);
        }
        let output = command.args(args).output().expect("Git runs");
        let says = String::from_utf8_lossy(&output.stderr).into_owned();
        assert!(output.status.success(), "git {args:?}: {says}");
    }

    /// Makes a repository of what is in a folder, all of it committed.
    pub fn commit_all(folder: &Path) {
        git(folder, &["init", "--quiet"]);
        git(folder, &["add", "--all"]);
        git(folder, &["commit", "--quiet", "--message", "All"]);
    }

    /// The state that these parts of a status give, in the repository `/cws`.
    fn read(parts: &[&str]) -> GitState {
        GitState::read(Path::new("/cws"), &format!("{}\0", parts.join("\0")))
    }

    /// The letter of a file or a folder.
    fn letter(state: &GitState, name: &str) -> Option<&'static str> {
        state
            .change(&path_key(&Path::new("/cws").join(name)))
            .map(Change::letter)
    }

    #[test]
    fn each_kind_of_change_has_its_letter() {
        let state = read(&[
            "## main...origin/main [ahead 1]",
            " M docs/review.md",
            "MM both.bas",
            "A  new.bas",
            "AM newer.bas",
            "UU rules/army.bm",
            "AA rules/navy.bm",
            "?? a note.txt",
            "?? Käse/größe.txt",
            "R  now.bm",
            "before.bm",
            " D gone/old.bm",
        ]);
        assert_eq!(state.branch, "main");
        for (name, expected) in [
            ("docs/review.md", Some("M")),
            ("docs", Some("M")),
            ("both.bas", Some("M")),
            ("new.bas", Some("A")),
            ("newer.bas", Some("A")),
            ("rules/army.bm", Some("!")),
            ("rules/navy.bm", Some("!")),
            ("rules", Some("!")),
            ("a note.txt", Some("U")),
            ("Käse/größe.txt", Some("U")),
            ("Käse", Some("U")),
            ("now.bm", Some("A")),
            ("before.bm", None),
            ("gone", Some("M")),
            ("cws.bas", None),
            ("", None),
        ] {
            assert_eq!(letter(&state, name), expected, "{name}");
        }
    }

    #[test]
    fn a_folder_has_what_counts_most_in_it() {
        let state = read(&["## main", "?? rules/a.bm", " M rules/b.bm", "?? rules/c.bm"]);
        assert_eq!(letter(&state, "rules"), Some("M"));
        // Taken out of the next commit, and there still.
        let state = read(&["## main", "D  kept.bm", "?? kept.bm"]);
        assert_eq!(letter(&state, "kept.bm"), Some("U"));
    }

    #[test]
    fn all_in_an_ignored_folder_is_ignored() {
        let state = read(&["## main", "!! tests/out/", "!! cws.exe"]);
        let is = |name: &str| state.is_ignored(&path_key(&Path::new("/cws").join(name)));
        assert!(is("tests/out") && is("tests/out/a/b.bas") && is("cws.exe"));
        assert!(!is("tests") && !is("tests/outer.bas") && !is("cws.bas"));
    }

    #[test]
    fn the_branch_is_the_first_line() {
        for (line, name) in [
            ("## main", "main"),
            ("## fix/a.b...origin/fix/a.b [ahead 1, behind 2]", "fix/a.b"),
            ("## No commits yet on trial", "trial"),
            ("## HEAD (no branch)", "no branch"),
        ] {
            assert_eq!(read(&[line]).branch, name);
        }
    }

    /// The real Git, asked about a folder inside a repository.
    #[test]
    fn a_repository_above_the_folder_counts() {
        let scratch = Scratch::new();
        let folder = scratch.0.join("game/rules");
        std::fs::create_dir_all(&folder).unwrap();
        for name in ["army.bm", "a navy.bm", "größe.bm"] {
            std::fs::write(folder.join(name), "x = 1\n").unwrap();
        }
        std::fs::write(scratch.0.join("game/.gitignore"), "*.exe\nout/\n").unwrap();
        commit_all(&scratch.0.join("game"));
        std::fs::write(folder.join("a navy.bm"), "x = 2\n").unwrap();
        std::fs::write(folder.join("größe.bm"), "x = 2\n").unwrap();
        std::fs::write(folder.join("new.bm"), "x = 2\n").unwrap();
        std::fs::write(folder.join("cws.exe"), "x").unwrap();
        let state = ask(Path::new("git"), &folder).unwrap();
        assert_eq!(state.branch, "main");
        let change = |name: &str| state.change(&path_key(&folder.join(name))).map(Change::letter);
        assert_eq!(change("army.bm"), None);
        assert_eq!(change("a navy.bm"), Some("M"));
        assert_eq!(change("größe.bm"), Some("M"));
        assert_eq!(change("new.bm"), Some("U"));
        assert!(state.is_ignored(&path_key(&folder.join("cws.exe"))));
        // A commit that is on no branch.
        git(&folder, &["checkout", "--quiet", "--detach"]);
        assert_eq!(ask(Path::new("git"), &folder).unwrap().branch, "no branch");
    }

    #[test]
    fn without_git_or_a_repository_there_is_nothing_to_say() {
        let scratch = Scratch::new();
        assert_eq!(ask(Path::new("git"), &scratch.0), None);
        // A `.git` that is no repository.
        std::fs::create_dir_all(scratch.0.join("game/.git")).unwrap();
        assert_eq!(ask(Path::new("git"), &scratch.0.join("game")), None);
        commit_nothing(&scratch.0);
        assert_eq!(ask(Path::new("no-such-git"), &scratch.0), None, "the system has no Git");
        assert_eq!(
            ask(Path::new("git"), &scratch.0.join("game")),
            None,
            "nor is the repository above it taken"
        );
    }

    /// Makes an empty repository.
    fn commit_nothing(folder: &Path) {
        git(folder, &["init", "--quiet"]);
    }
}
