//! The folder that the Files panel shows: which one it is, and what is in it, one level at a time (design D1 and D4 of
//! the OpenSpec change `files-and-search`). Nothing here knows about the window.

use std::path::{Path, PathBuf};

use crate::files::{name_of, path_key};

/// The folder of the program in front, unless the user opened one.
#[derive(Debug, Default)]
pub struct Folder {
    /// The one the user opened, which stays.
    opened: Option<PathBuf>,
    /// The one of the program in front. It is followed also while another one is opened.
    followed: Option<PathBuf>,
}

impl Folder {
    /// With the folder that was opened in the last session, if any.
    pub fn new(opened: Option<PathBuf>) -> Self {
        Self { opened, followed: None }
    }

    /// The folder to show, `None` when there is none yet.
    pub fn shown(&self) -> Option<&Path> {
        self.opened.as_deref().or(self.followed.as_deref())
    }

    /// The folder the user opened.
    pub fn opened(&self) -> Option<&Path> {
        self.opened.as_deref()
    }

    /// File, Open Folder.
    pub fn open(&mut self, folder: PathBuf) {
        self.opened = Some(folder);
    }

    /// File, Close Folder.
    pub fn close(&mut self) {
        self.opened = None;
    }

    /// `main` is the main file of the program in front. Its folder is taken unless the file is inside the one there is.
    pub fn follow(&mut self, main: &Path) {
        if !self.followed.as_deref().is_some_and(|folder| contains(folder, main)) {
            self.followed = main.parent().map(Path::to_path_buf);
        }
    }
}

/// Whether `path` is inside `folder`, at any depth.
pub fn contains(folder: &Path, path: &Path) -> bool {
    let folder = path_key(folder);
    path_key(path)
        .strip_prefix(folder.trim_end_matches('/'))
        .is_some_and(|rest| rest.starts_with('/') && rest.len() > 1)
}

/// The folders between `folder` and the file `path` in it, `folder` itself first.
pub fn folders_to(folder: &Path, path: &Path) -> Vec<PathBuf> {
    let mut between: Vec<PathBuf> = path
        .ancestors()
        .skip(1)
        .take_while(|above| contains(folder, above))
        .map(Path::to_path_buf)
        .collect();
    between.push(folder.to_path_buf());
    between.reverse();
    between
}

/// A file or a folder in a folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// Its whole path.
    pub path: PathBuf,
    /// Whether it is a folder.
    pub folder: bool,
}

/// What is directly in a folder, or why it could not be read.
pub type Level = Result<Vec<Entry>, String>;

/// Reads what is directly in `folder`: folders first, each kind by name in any case, without what is hidden.
pub fn read_level(folder: &Path) -> Level {
    let found = std::fs::read_dir(folder).map_err(|error| error.to_string())?;
    let mut entries: Vec<Entry> = found
        .filter_map(|entry| {
            let entry = entry.ok()?;
            let path = entry.path();
            if is_hidden(&entry) {
                return None;
            }
            // A link counts as what it leads to.
            let folder = match entry.file_type() {
                Ok(kind) if kind.is_symlink() => path.is_dir(),
                Ok(kind) => kind.is_dir(),
                Err(_) => false,
            };
            Some(Entry { path, folder })
        })
        .collect();
    entries.sort_by_cached_key(|entry| {
        let name = name_of(&entry.path);
        (!entry.folder, name.to_lowercase(), name)
    });
    Ok(entries)
}

/// Whether the system or a dot before its name says that an entry is hidden.
fn is_hidden(entry: &std::fs::DirEntry) -> bool {
    /// Windows' `FILE_ATTRIBUTE_HIDDEN`.
    #[cfg(windows)]
    const HIDDEN: u32 = 2;
    #[cfg(windows)]
    if entry
        .metadata()
        .is_ok_and(|about| std::os::windows::fs::MetadataExt::file_attributes(&about) & HIDDEN != 0)
    {
        return true;
    }
    entry.file_name().to_string_lossy().starts_with('.')
}

/// A folder that this user may not read, for tests. It can be read again when it is dropped.
#[cfg(test)]
pub struct Locked(pub PathBuf);

#[cfg(test)]
impl Locked {
    /// Makes the folder.
    pub fn new(path: PathBuf) -> Self {
        std::fs::create_dir_all(&path).unwrap();
        let locked = Self(path);
        locked.lock(true);
        locked
    }

    /// Forbids or allows reading it. The group is "everyone" on every Windows, whatever its language.
    #[cfg(windows)]
    fn lock(&self, lock: bool) {
        let change = if lock {
            ["/deny", "*S-1-1-0:(RD)"]
        } else {
            ["/remove:d", "*S-1-1-0"]
        };
        let done = std::process::Command::new("icacls").arg(&self.0).args(change).output();
        assert!(done.unwrap().status.success());
    }

    /// Forbids or allows reading it.
    #[cfg(not(windows))]
    fn lock(&self, lock: bool) {
        use std::os::unix::fs::PermissionsExt as _;
        let mode = if lock { 0o000 } else { 0o755 };
        std::fs::set_permissions(&self.0, std::fs::Permissions::from_mode(mode)).unwrap();
    }
}

#[cfg(test)]
impl Drop for Locked {
    /// Allows reading it again, so that the test's folder can be removed.
    fn drop(&mut self) {
        self.lock(false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::window_tests::Scratch;

    /// The folder shown after going to these main files in order.
    fn after(mains: &[&str]) -> Option<PathBuf> {
        let mut folder = Folder::default();
        for main in mains {
            folder.follow(Path::new(main));
        }
        folder.shown().map(Path::to_path_buf)
    }

    /// The names in a level, a folder's with a `/`.
    fn names(level: &Level) -> Vec<String> {
        let entries = level.as_ref().unwrap().iter();
        entries
            .map(|entry| format!("{}{}", name_of(&entry.path), if entry.folder { "/" } else { "" }))
            .collect()
    }

    #[test]
    fn the_folder_is_the_one_of_the_program_in_front() {
        assert_eq!(after(&[]), None);
        assert_eq!(after(&["/cws/cws.bas"]), Some("/cws".into()));
        // Its files are inside it.
        assert_eq!(
            after(&["/cws/cws.bas", "/cws/tests/rules_test.bas"]),
            Some("/cws".into())
        );
        // The program of an include file is known later, and is in the folder above.
        assert_eq!(after(&["/cws/commands/army.bm"]), Some("/cws/commands".into()));
        assert_eq!(after(&["/cws/commands/army.bm", "/cws/cws.bas"]), Some("/cws".into()));
        // A name that only starts the same is another folder.
        assert_eq!(after(&["/cws/cws.bas", "/cws2/a.bas"]), Some("/cws2".into()));
        // A file at the top of a drive.
        assert_eq!(after(&["/a.bas", "/games/b.bas"]), Some("/".into()));
    }

    #[test]
    fn an_opened_folder_stays_until_it_is_closed() {
        let mut folder = Folder::new(Some("/games".into()));
        folder.follow(Path::new("/cws/cws.bas"));
        assert_eq!(folder.shown(), Some(Path::new("/games")));
        folder.open("/more".into());
        assert_eq!(folder.shown(), Some(Path::new("/more")));
        folder.close();
        assert_eq!(folder.shown(), Some(Path::new("/cws")));
    }

    #[test]
    fn the_folders_to_a_file_start_with_the_top_one() {
        let folders = folders_to(Path::new("/cws"), Path::new("/cws/draw/map/tile.bm"));
        assert_eq!(
            folders,
            [PathBuf::from("/cws"), "/cws/draw".into(), "/cws/draw/map".into()]
        );
        assert_eq!(
            folders_to(Path::new("/cws"), Path::new("/cws/a.bas")),
            [PathBuf::from("/cws")]
        );
    }

    #[test]
    fn a_level_has_folders_first_and_nothing_hidden() {
        let scratch = Scratch::new();
        for folder in ["draw", "Commands", ".git"] {
            std::fs::create_dir(scratch.0.join(folder)).unwrap();
        }
        for file in ["cws.bas", "Army.bm", "title.png", ".gitignore", "draw/line.bm"] {
            std::fs::write(scratch.0.join(file), "").unwrap();
        }
        #[cfg(windows)]
        {
            std::fs::write(scratch.0.join("desktop.ini"), "").unwrap();
            let hide = std::process::Command::new("attrib")
                .arg("+h")
                .arg(scratch.0.join("desktop.ini"))
                .status();
            assert!(hide.unwrap().success());
        }
        assert_eq!(
            names(&read_level(&scratch.0)),
            ["Commands/", "draw/", "Army.bm", "cws.bas", "title.png"]
        );
    }

    #[test]
    fn a_folder_that_cannot_be_read_says_why() {
        let scratch = Scratch::new();
        assert!(!read_level(&scratch.0.join("gone")).unwrap_err().is_empty());
        assert_eq!(read_level(&scratch.0), Ok(Vec::new()), "an empty one is no error");
        let locked = Locked::new(scratch.0.join("locked"));
        assert!(!read_level(&locked.0).unwrap_err().is_empty());
    }
}
