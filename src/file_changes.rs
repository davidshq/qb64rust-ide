//! Making, renaming, moving, copying and deleting files, for the tree of the Files view (design D15 and D16 of the OpenSpec
//! change `window-and-files`). Nothing here knows about the window: what belongs to a file there moves in
//! `files_moving.rs`.

use std::path::{Path, PathBuf};

use crate::files::{name_of, same_path};
use crate::folder::contains;

/// The names that Windows keeps for devices, with any ending.
const DEVICES: [&str; 4] = ["con", "prn", "aux", "nul"];

/// Why the system does not allow `name`, if so.
fn not_allowed(name: &str) -> Option<String> {
    if name.contains(['\\', '/']) {
        return Some("A name cannot hold \\ or /".into());
    }
    if name == "." || name == ".." || name.contains('\0') {
        return Some(format!("“{name}” is not a name"));
    }
    if !cfg!(windows) {
        return None;
    }
    if let Some(character) = name.chars().find(|c| "<>:\"|?*".contains(*c)) {
        return Some(format!("Windows allows no {character} in a name"));
    }
    if name.chars().any(|c| u32::from(c) < 32) {
        return Some("Windows allows no control character in a name".into());
    }
    if name.ends_with('.') {
        return Some("Windows allows no dot at the end of a name".into());
    }
    let stem = name.split('.').next().unwrap_or(name).trim_end().to_ascii_lowercase();
    let numbered = |device: &str| {
        let number = stem.strip_prefix(device);
        number.is_some_and(|number| number.len() == 1 && ("1"..="9").contains(&number))
    };
    if DEVICES.contains(&stem.as_str()) || numbered("com") || numbered("lpt") {
        return Some(format!("Windows keeps the name {stem} for itself"));
    }
    None
}

/// The name in `folder` that is `name` in any letter case, unless it is that of the file `old`.
fn taken(folder: &Path, name: &str, old: Option<&Path>) -> Option<String> {
    let old = old.filter(|old| old.parent().is_some_and(|parent| same_path(parent, folder)));
    let old = old.map(name_of);
    let name = name.to_lowercase();
    let entries = std::fs::read_dir(folder).ok()?.flatten();
    let mut names = entries.map(|entry| entry.file_name().to_string_lossy().into_owned());
    names.find(|other| other.to_lowercase() == name && old.as_ref() != Some(other))
}

/// The place in `folder` for what is to be called `typed`, or why that cannot be. `old` is what gets the name.
pub fn place_for(folder: &Path, typed: &str, old: Option<&Path>) -> Result<PathBuf, String> {
    let name = typed.trim();
    if let Some(why) = not_allowed(name) {
        return Err(why);
    }
    match taken(folder, name, old) {
        Some(other) => Err(format!("{other} exists already")),
        None => Ok(folder.join(name)),
    }
}

/// The name of a new file: one without an extension is a BASIC file. A name that starts with a dot has none of its own.
pub fn with_ending(typed: &str) -> String {
    let name = typed.trim();
    if name.contains('.') {
        name.into()
    } else {
        format!("{name}.bas")
    }
}

/// What the system says when it refuses a change.
fn refused(error: std::io::Error) -> String {
    error.to_string()
}

/// Makes the empty file `path`, or the folder.
pub fn make(path: &Path, folder: bool) -> Result<(), String> {
    if folder {
        return std::fs::create_dir(path).map_err(refused);
    }
    // Not one that came there meanwhile.
    let file = std::fs::File::options().write(true).create_new(true).open(path);
    file.map(|_| ()).map_err(refused)
}

/// Gives the file or the folder `old` the place `new`, which [`place_for`] or [`place_in`] gave. What came there
/// meanwhile is not replaced.
pub fn rename(old: &Path, new: &Path) -> Result<(), String> {
    move_only(old, new).map_err(|error| match error.kind() {
        std::io::ErrorKind::AlreadyExists => format!("{} exists already", name_of(new)),
        _ => refused(error),
    })
}

/// Renames `old`, or fails when `new` is there. `std::fs::rename` would replace that file.
#[cfg(windows)]
fn move_only(old: &Path, new: &Path) -> std::io::Result<()> {
    use windows_sys::Win32::Storage::FileSystem::MoveFileExW;

    let (old, new) = (wide(old)?, wide(new)?);
    // SAFETY: both paths end with a null and live until the call returns.
    match unsafe { MoveFileExW(old.as_ptr(), new.as_ptr(), 0) } {
        0 => Err(std::io::Error::last_os_error()),
        _ => Ok(()),
    }
}

/// Renames `old`, or fails when `new` is another file that is there.
#[cfg(not(windows))]
fn move_only(old: &Path, new: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::MetadataExt as _;

    let file = |path: &Path| path.symlink_metadata().map(|about| (about.dev(), about.ino()));
    // It is the same file when only the letter case changes and the disk does not heed that.
    if let Ok(there) = file(new)
        && there != file(old)?
    {
        return Err(std::io::ErrorKind::AlreadyExists.into());
    }
    std::fs::rename(old, new)
}

/// A path as Windows' functions take it, with a null at its end. A long one gets the prefix that allows its length, as
/// `std::fs` does.
#[cfg(windows)]
fn wide(path: &Path) -> std::io::Result<Vec<u16>> {
    use std::os::windows::ffi::OsStrExt as _;

    /// From this length on a folder needs the prefix, and a file soon after.
    const LONG: usize = 248;
    let whole: Vec<u16> = std::path::absolute(path)?.as_os_str().encode_wide().collect();
    let starts = |with: &str| whole.starts_with(&with.encode_utf16().collect::<Vec<_>>());
    let (prefix, cut) = if whole.len() < LONG || starts(r"\\?\") {
        ("", 0)
    } else if starts(r"\\") {
        (r"\\?\UNC\", 2)
    } else {
        (r"\\?\", 0)
    };
    let rest = whole[cut..].iter().copied();
    Ok(prefix.encode_utf16().chain(rest).chain([0]).collect())
}

/// The place that `old` gets in `folder` when it is moved there; `None` when it is there already.
pub fn place_in(old: &Path, folder: &Path) -> Result<Option<PathBuf>, String> {
    if same_path(old, folder) || contains(old, folder) {
        return Err("a folder cannot be moved into itself".into());
    }
    if old.parent().is_some_and(|parent| same_path(parent, folder)) {
        return Ok(None);
    }
    let name = name_of(old);
    match taken(folder, &name, None) {
        Some(other) => Err(format!("{other} exists already in {}", name_of(folder))),
        None => Ok(Some(folder.join(name))),
    }
}

/// The name that a copy of `old` gets in `folder`: its own, else with "copy" at its end, and a number from the second on.
fn copy_name(old: &Path, folder: &Path) -> String {
    let name = name_of(old);
    let (stem, ending) = match name.rfind('.') {
        Some(dot) if dot > 0 && !old.is_dir() => name.split_at(dot),
        _ => (name.as_str(), ""),
    };
    let copies = (1..).map(|n| match n {
        1 => format!("{stem} copy{ending}"),
        n => format!("{stem} copy {n}{ending}"),
    });
    let mut names = std::iter::once(name.clone()).chain(copies);
    names
        .find(|name| taken(folder, name, None).is_none())
        .unwrap_or_default()
}

/// Copies the file or the folder `old` into `folder`, and gives the copy's place. A copy that fails leaves nothing.
pub fn copy_into(old: &Path, folder: &Path) -> Result<PathBuf, String> {
    if same_path(old, folder) || contains(old, folder) {
        return Err("a folder cannot be copied into itself".into());
    }
    let new = folder.join(copy_name(old, folder));
    if !old.is_dir() {
        return std::fs::copy(old, &new).map(|_| new).map_err(refused);
    }
    std::fs::create_dir(&new).map_err(refused)?;
    match copy_contents(old, &new) {
        Ok(()) => Ok(new),
        Err(error) => {
            // It was made here, so nothing else is in it.
            let _ = std::fs::remove_dir_all(&new);
            Err(refused(error))
        }
    }
}

/// Copies what is in the folder `old` into the folder `new`. A link to a folder is refused: it may lead back here.
fn copy_contents(old: &Path, new: &Path) -> std::io::Result<()> {
    for entry in std::fs::read_dir(old)? {
        let entry = entry?;
        let (from, to) = (entry.path(), new.join(entry.file_name()));
        let kind = entry.file_type()?;
        if kind.is_symlink() && from.is_dir() {
            let why = format!("{} is a link to a folder", from.display());
            return Err(std::io::Error::other(why));
        }
        if kind.is_dir() {
            std::fs::create_dir(&to)?;
            copy_contents(&from, &to)?;
        } else {
            std::fs::copy(&from, &to)?;
        }
    }
    Ok(())
}

/// Moves a file or a folder to the Recycle Bin. Windows itself warns before it deletes one for good, and the answer is
/// whether it is gone: the user may say no there. It waits for that answer, so it is not for the window's thread.
#[cfg(windows)]
pub fn recycle(path: &Path, owner: isize) -> Result<bool, String> {
    use std::os::windows::ffi::OsStrExt as _;
    use windows_sys::Win32::UI::Shell::{
        FO_DELETE, FOF_ALLOWUNDO, FOF_WANTNUKEWARNING, SHFILEOPSTRUCTW, SHFileOperationW,
    };

    // A path that is not whole would not go to the Recycle Bin.
    let whole = std::path::absolute(path).map_err(refused)?;
    // The list of paths ends with a second null.
    let from: Vec<u16> = whole.as_os_str().encode_wide().chain([0, 0]).collect();
    // SAFETY: a null of every field is what the function's page asks for in those that are not used.
    let mut asked: SHFILEOPSTRUCTW = unsafe { std::mem::zeroed() };
    asked.hwnd = owner as _;
    asked.wFunc = FO_DELETE;
    asked.pFrom = from.as_ptr();
    asked.fFlags = (FOF_ALLOWUNDO | FOF_WANTNUKEWARNING) as u16;
    // SAFETY: `asked` is whole, and `from` lives until the call returns.
    let code = unsafe { SHFileOperationW(&raw mut asked) };
    /// `ERROR_CANCELLED`: the user said no.
    const CANCELLED: i32 = 1223;
    match code {
        0 => Ok(asked.fAnyOperationsAborted == 0),
        CANCELLED => Ok(false),
        // The function's own codes, which are older than Windows' and mean something else there.
        0x78 | 0x86 => Err("Windows does not let this user delete it".into()),
        0x79 | 0x81 | 0xB7 => Err("its path is too long for the Recycle Bin".into()),
        0x71..=0x88 | 0x402 | 0x1_0000 | 0x1_0074 => Err(format!("Windows gave the code 0x{code:X}")),
        code => Err(refused(std::io::Error::from_raw_os_error(code))),
    }
}

/// There is no Recycle Bin for the IDE on this system yet, and nothing is deleted for good in its place.
#[cfg(not(windows))]
pub fn recycle(_path: &Path, _owner: isize) -> Result<bool, String> {
    Err("the IDE knows only the Recycle Bin of Windows".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::window_tests::Scratch;

    /// A folder with these files, each holding its own name; a name that ends in `/` is a folder.
    fn with(names: &[&str]) -> Scratch {
        let scratch = Scratch::new();
        for name in names {
            let path = scratch.0.join(name);
            if name.ends_with('/') {
                std::fs::create_dir_all(path).unwrap();
            } else {
                std::fs::create_dir_all(path.parent().unwrap()).unwrap();
                std::fs::write(path, name).unwrap();
            }
        }
        scratch
    }

    /// The names in a folder, in order.
    fn names(folder: &Path) -> Vec<String> {
        let entries = std::fs::read_dir(folder).unwrap().flatten();
        let mut names: Vec<String> = entries.map(|e| e.file_name().into_string().unwrap()).collect();
        names.sort();
        names
    }

    /// Run by hand: the file is then looked for in the Recycle Bin and put back.
    #[cfg(windows)]
    #[test]
    #[ignore = "it uses the real Recycle Bin"]
    fn a_file_goes_to_the_recycle_bin() {
        let scratch = with(&["recycled.bm"]);
        let file = scratch.0.join("recycled.bm");
        assert_eq!(recycle(&file, 0), Ok(true));
        assert!(!file.exists());
        println!("{}", file.display());
    }

    #[test]
    fn a_name_that_cannot_be_used_is_refused() {
        let scratch = with(&["battle.bm"]);
        let why = |name: &str| place_for(&scratch.0, name, None).unwrap_err();
        assert_eq!(why("Battle.BM"), "battle.bm exists already");
        assert!(why("a/b.bm").contains("\\ or /") && why("a\\b.bm").contains("\\ or /"));
        assert!(why("..").contains("is not a name"));
        assert_eq!(
            place_for(&scratch.0, " navy.bm ", None),
            Ok(scratch.0.join("navy.bm")),
            "spaces around a name are not meant"
        );
        #[cfg(windows)]
        for name in [
            "what?.bm", "a:b", "turn.", "con", "NUL.bm", "com1.bas", "lpt9", "a\u{1}",
        ] {
            assert!(why(name).starts_with("Windows"), "{name}");
        }
        for name in ["console.bm", "com10.bm", "company.bm", "größe.bm"] {
            assert!(place_for(&scratch.0, name, None).is_ok(), "{name}");
        }
    }

    #[test]
    fn a_new_file_without_an_extension_is_basic() {
        for (typed, name) in [
            ("turn", "turn.bas"),
            ("supply.bm", "supply.bm"),
            (".gitignore", ".gitignore"),
        ] {
            assert_eq!(with_ending(typed), name);
        }
    }

    #[test]
    fn a_file_and_a_folder_are_made_but_not_twice() {
        let scratch = with(&[]);
        make(&scratch.0.join("a.bas"), false).unwrap();
        make(&scratch.0.join("music"), true).unwrap();
        assert_eq!(names(&scratch.0), ["a.bas", "music"]);
        std::fs::write(scratch.0.join("a.bas"), "PRINT").unwrap();
        assert!(make(&scratch.0.join("a.bas"), false).is_err());
        assert!(make(&scratch.0.join("music"), true).is_err());
        assert_eq!(std::fs::read_to_string(scratch.0.join("a.bas")).unwrap(), "PRINT");
    }

    #[test]
    fn only_the_letter_case_changes() {
        let scratch = with(&["ARMY.BM"]);
        let old = scratch.0.join("ARMY.BM");
        let new = place_for(&scratch.0, "army.bm", Some(&old)).unwrap();
        rename(&old, &new).unwrap();
        assert_eq!(names(&scratch.0), ["army.bm"]);
    }

    #[test]
    fn a_rename_replaces_nothing() {
        let scratch = with(&["a.bm", "b.bm", "rules/a.bm", "law/"]);
        let at = |name: &str| scratch.0.join(name);
        assert_eq!(rename(&at("a.bm"), &at("b.bm")), Err("b.bm exists already".into()));
        assert_eq!(std::fs::read_to_string(at("a.bm")).unwrap(), "a.bm");
        assert_eq!(std::fs::read_to_string(at("b.bm")).unwrap(), "b.bm");
        assert_eq!(rename(&at("rules"), &at("law")), Err("law exists already".into()));
        assert!(rename(&at("none"), &at("c.bm")).is_err());
    }

    /// Windows' old limit is 260 characters.
    #[test]
    fn a_long_path_is_renamed() {
        let scratch = with(&["a.bm"]);
        let deep = scratch.0.join("d".repeat(120)).join("e".repeat(120));
        std::fs::create_dir_all(&deep).unwrap();
        rename(&scratch.0.join("a.bm"), &deep.join("a.bm")).unwrap();
        rename(&deep.join("a.bm"), &deep.join("b.bm")).unwrap();
        assert_eq!(names(&deep), ["b.bm"]);
        let other = deep.with_file_name("f".repeat(120));
        rename(&deep, &other).unwrap();
        assert_eq!(names(&other), ["b.bm"]);
    }

    #[test]
    fn copies_get_the_word_and_a_number() {
        let scratch = with(&["turn.bm", "v1.2/a.bm", "v1.2/deep/b.bm", "rules/"]);
        let copy = |name: &str, folder: &str| {
            let new = copy_into(&scratch.0.join(name), &scratch.0.join(folder)).unwrap();
            name_of(&new)
        };
        assert_eq!(copy("turn.bm", ""), "turn copy.bm");
        assert_eq!(copy("turn.bm", ""), "turn copy 2.bm");
        assert_eq!(copy("turn.bm", "rules"), "turn.bm");
        assert_eq!(copy("v1.2", ""), "v1.2 copy");
        assert_eq!(names(&scratch.0.join("v1.2 copy")), ["a.bm", "deep"]);
        let deep = scratch.0.join("v1.2 copy/deep/b.bm");
        assert_eq!(std::fs::read_to_string(deep).unwrap(), "v1.2/deep/b.bm");
    }

    #[test]
    fn a_folder_does_not_go_into_itself() {
        let scratch = with(&["rules/army/a.bm", "rules2/", "battle.bm", "rules2/Battle.bm"]);
        let at = |name: &str| scratch.0.join(name);
        for folder in ["rules", "rules/army"] {
            let why = place_in(&at("rules"), &at(folder)).unwrap_err();
            assert_eq!(why, "a folder cannot be moved into itself");
            assert!(copy_into(&at("rules"), &at(folder)).is_err());
        }
        assert_eq!(
            place_in(&at("rules"), &at("rules2")),
            Ok(Some(at("rules2").join("rules")))
        );
        assert_eq!(place_in(&at("rules"), &scratch.0), Ok(None), "it is there already");
        let why = place_in(&at("battle.bm"), &at("rules2")).unwrap_err();
        assert_eq!(why, "Battle.bm exists already in rules2");
    }
}
