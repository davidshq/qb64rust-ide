//! The local history: the earlier versions of each file, kept by the IDE without Git (design D7 of the OpenSpec change
//! `files-and-session`). Nothing here knows about the window.
//!
//! A file's versions are in a folder of its own, one compressed file each, named by the version's time and encoding.
//! So nothing but the versions themselves can be damaged, and a damaged one costs no other.

use std::io::{Read as _, Write as _};
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::files::{Encoding, hash, moved, name_of, path_key, same_path, write_whole};
use crate::settings::refused;

/// What the history keeps of each file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// Every version of this many days is kept. Only days on which the file was saved count.
    pub every_version_days: u64,
    /// After them, the last version of each day, up to this many days in all.
    pub days: u64,
    /// The most versions, if there is a limit.
    pub versions: Option<u64>,
    /// The most space for the versions, compressed, in millions of bytes.
    pub megabytes: u64,
}

impl Default for Limits {
    /// What holds without a setting.
    fn default() -> Self {
        Self {
            every_version_days: 30,
            days: 365,
            versions: None,
            megabytes: 250,
        }
    }
}

impl Limits {
    /// Whether no version is kept: both numbers of days are 0.
    pub fn off(&self) -> bool {
        self.every_version_days == 0 && self.days == 0
    }

    /// The limits in the part `history` of `settings.json`; what is wrong in it is added to `wrong`. A setting that is wrong
    /// counts as not given.
    pub fn read(history: &Value, wrong: &mut Vec<String>) -> Self {
        let mut limits = Self::default();
        let mut number = |key: &str, least: u64| {
            let value = history.get(key).filter(|v| !v.is_null())?;
            let number = value.as_u64().filter(|n| *n >= least);
            if number.is_none() {
                wrong.push(refused(key, &format!("a whole number from {least}"), value));
            }
            number
        };
        if let Some(n) = number("every_version_days", 0) {
            limits.every_version_days = n;
        }
        if let Some(n) = number("days", 0) {
            limits.days = n;
        }
        limits.versions = number("versions", 1);
        if let Some(n) = number("megabytes", 1) {
            limits.megabytes = n;
        }
        limits
    }

    /// Which versions stay, given the day and the size of each, the newest first.
    fn kept(&self, versions: &[(i64, u64)]) -> Vec<bool> {
        let days = self.days.max(self.every_version_days);
        let mut day_count = 0;
        let mut last_day = None;
        let mut kept: Vec<bool> = versions
            .iter()
            .enumerate()
            .map(|(ix, (day, _))| {
                let last_of_its_day = last_day != Some(*day);
                if last_of_its_day {
                    last_day = Some(*day);
                    day_count += 1;
                }
                ix == 0 || day_count <= self.every_version_days || (last_of_its_day && day_count <= days)
            })
            .collect();
        let (mut count, mut bytes) = (0, 0);
        let mut full = false;
        for (ix, (_, size)) in versions.iter().enumerate() {
            if !kept[ix] {
                continue;
            }
            count += 1;
            bytes += size;
            full |= self.versions.is_some_and(|most| count > most) || bytes > self.megabytes.saturating_mul(1_000_000);
            kept[ix] = ix == 0 || !full;
        }
        kept
    }
}

/// One version of a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Version {
    /// When it was saved, in milliseconds since 1970.
    pub time: i64,
    /// The encoding of its bytes.
    pub encoding: Encoding,
    /// Its size on disk, compressed.
    size: u64,
    /// The file that holds it.
    file: PathBuf,
}

impl Version {
    /// The bytes as they were saved.
    pub fn read(&self) -> std::io::Result<Vec<u8>> {
        let mut bytes = Vec::new();
        flate2::read::GzDecoder::new(std::fs::File::open(&self.file)?).read_to_end(&mut bytes)?;
        Ok(bytes)
    }

    /// Its date and time where the user is, for the list.
    pub fn when(&self) -> String {
        local(self.time).strftime("%Y-%m-%d %H:%M:%S").to_string()
    }
}

/// A time in the system's time zone.
fn local(time: i64) -> jiff::ZonedDateTime {
    jiff::Timestamp::from_millisecond(time)
        .unwrap_or_default()
        .to_zoned_datetime(jiff::tz::TimeZone::system())
}

/// The day a time is on where the user is, as a number that is one more for the next day.
fn day(time: i64) -> i64 {
    let date = local(time).date();
    i64::from(date.year()) * 366 + i64::from(date.day_of_year())
}

/// The file in a history's folder that says whose versions these are.
const NOTE: &str = "file.json";

/// Writes the path of the file into its history's folder.
fn write_note(folder: &Path, path: &Path) -> std::io::Result<()> {
    let text = serde_json::json!({ "version": 1, "path": path.to_string_lossy() }).to_string();
    write_whole(&folder.join(NOTE), text.as_bytes())
}

/// The histories of all files.
pub struct History {
    folder: PathBuf,
    /// What is kept.
    pub limits: Limits,
}

impl History {
    /// The histories in the IDE's data folder `data`.
    pub fn new(data: &Path, limits: Limits) -> Self {
        let folder = data.join("history");
        Self { folder, limits }
    }

    /// The folder of a file's versions: its name, so that a person finds it, and its path's hash.
    fn folder_of(&self, path: &Path) -> PathBuf {
        let key = path_key(path);
        self.folder
            .join(format!("{}-{}", name_of(path), &hash(key.as_bytes())[..16]))
    }

    /// The versions of a file, the newest first.
    pub fn versions(&self, path: &Path) -> Vec<Version> {
        let Ok(entries) = std::fs::read_dir(self.folder_of(path)) else {
            return Vec::new();
        };
        let mut versions: Vec<Version> = entries
            .flatten()
            .filter_map(|entry| {
                let name = entry.file_name().into_string().ok()?;
                let (time, encoding) = name.strip_suffix(".gz")?.split_once('.')?;
                Some(Version {
                    time: time.parse().ok()?,
                    encoding: Encoding::from_id(encoding)?,
                    size: entry.metadata().ok()?.len(),
                    file: entry.path(),
                })
            })
            .collect();
        versions.sort_by_key(|version| std::cmp::Reverse(version.time));
        versions
    }

    /// Adds `bytes` as the version of `path` at `time`, unless it is the same as the newest or the history is off.
    /// Then what the limits no longer keep goes. Says whether it was added.
    pub fn add(&self, path: &Path, bytes: &[u8], encoding: Encoding, time: i64) -> std::io::Result<bool> {
        if self.limits.off() {
            return Ok(false);
        }
        let versions = self.versions(path);
        let newest = versions.first();
        if let Some(newest) = newest
            && newest.encoding == encoding
            && newest.read().is_ok_and(|old| old == bytes)
        {
            return Ok(false);
        }
        // Two saves in one millisecond, or a clock set back, still give a version after the newest.
        let time = newest.map_or(time, |newest| time.max(newest.time + 1));
        let folder = self.folder_of(path);
        if !folder.join(NOTE).exists() {
            write_note(&folder, path)?;
        }
        let mut packed = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        packed.write_all(bytes)?;
        let file = folder.join(format!("{time}.{}.gz", encoding.id()));
        write_whole(&file, &packed.finish()?)?;
        self.thin(path);
        Ok(true)
    }

    /// The file or the folder `old` was renamed to `new`: the versions go along, of a folder those of every file that was
    /// in it. All are tried, and the error is that of the first that did not go.
    pub fn renamed(&self, old: &Path, new: &Path) -> std::io::Result<()> {
        let Ok(entries) = std::fs::read_dir(&self.folder) else {
            // No file has a history yet.
            return Ok(());
        };
        let mut done = Ok(());
        let folders: Vec<PathBuf> = entries.flatten().map(|entry| entry.path()).collect();
        for folder in folders {
            let note = std::fs::read_to_string(folder.join(NOTE)).unwrap_or_default();
            let note: Value = serde_json::from_str(&note).unwrap_or_default();
            let from = note["path"].as_str().map(PathBuf::from);
            if let Some(from) = from
                && let Some(to) = moved(&from, old, new)
            {
                done = done.and(self.move_versions(&folder, &from, &to));
            }
        }
        done
    }

    /// Moves the versions in `folder`, which are those of `from`, to `to`. When that path had a file before, whose
    /// versions are still there, both are kept.
    fn move_versions(&self, folder: &Path, from: &Path, to: &Path) -> std::io::Result<()> {
        let there = self.folder_of(to);
        if same_path(from, to) || !there.exists() {
            std::fs::rename(folder, &there)?;
        } else {
            for version in std::fs::read_dir(folder)? {
                let name = version?.file_name();
                std::fs::rename(folder.join(&name), there.join(&name))?;
            }
            std::fs::remove_dir(folder)?;
        }
        write_note(&there, to)
    }

    /// Removes the versions of a file that the limits do not keep. One that cannot be removed stays until next time.
    fn thin(&self, path: &Path) {
        let versions = self.versions(path);
        let facts: Vec<(i64, u64)> = versions.iter().map(|v| (day(v.time), v.size)).collect();
        for (version, kept) in versions.iter().zip(self.limits.kept(&facts)) {
            if !kept {
                let _ = std::fs::remove_file(&version.file);
            }
        }
    }
}

/// The time now, in milliseconds since 1970.
pub fn now() -> i64 {
    jiff::Timestamp::now().as_millisecond()
}

/// What differs between two texts, as a unified patch; empty when they are the same.
pub fn patch(old: &str, new: &str) -> String {
    if old == new {
        return String::new();
    }
    similar::TextDiff::from_lines(old, new)
        .unified_diff()
        .context_radius(3)
        .header("a/program.bas", "b/program.bas")
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::window_tests::Scratch;

    #[test]
    fn versions_follow_a_renamed_folder() {
        let scratch = Scratch::new();
        let history = History::new(&scratch.0, Limits::default());
        let add = |path: &str, text: &str, time| {
            let added = history.add(Path::new(path), text.as_bytes(), Encoding::Utf8, time);
            assert!(added.unwrap());
        };
        let texts = |path: &str| -> Vec<String> {
            let versions = history.versions(Path::new(path));
            let text = |version: &Version| String::from_utf8(version.read().unwrap()).unwrap();
            versions.iter().map(text).collect()
        };
        add("rules/a.bm", "1", 1_000);
        add("rules/a.bm", "2", 2_000);
        add("a.bm", "other", 1_500);
        history.renamed(Path::new("rules"), Path::new("law")).unwrap();
        assert_eq!(texts("law/a.bm"), ["2", "1"]);
        assert!(texts("rules/a.bm").is_empty());
        // On to a name that had versions of its own, and a change of the letter case.
        history.renamed(Path::new("law/a.bm"), Path::new("a.bm")).unwrap();
        assert_eq!(texts("a.bm"), ["2", "other", "1"]);
        history.renamed(Path::new("a.bm"), Path::new("A.BM")).unwrap();
        assert_eq!(texts("A.BM").len(), 3);
        history.renamed(Path::new("A.BM"), Path::new("b.bm")).unwrap();
        assert_eq!(texts("b.bm").len(), 3);
    }

    /// The indexes of the versions that stay.
    fn kept(limits: Limits, versions: &[(i64, u64)]) -> Vec<usize> {
        let kept = limits.kept(versions);
        (0..versions.len()).filter(|ix| kept[*ix]).collect()
    }

    /// `count` versions on each of `days` days, one byte each, the newest first.
    fn saved(days: i64, count: usize) -> Vec<(i64, u64)> {
        (0..days).rev().flat_map(|day| vec![(day, 1); count]).collect()
    }

    #[test]
    fn a_busy_day_last_week_keeps_every_version() {
        let mut versions = vec![(7, 1)];
        versions.extend(vec![(0, 1); 40]);
        assert_eq!(kept(Limits::default(), &versions).len(), 41);
    }

    #[test]
    fn past_the_first_days_one_a_day_is_kept() {
        let mut versions = saved(30, 1).into_iter().map(|(d, s)| (d + 1, s)).collect::<Vec<_>>();
        versions.extend(vec![(0, 1); 40]);
        let kept = kept(Limits::default(), &versions);
        assert_eq!(
            kept,
            (0..=30).collect::<Vec<_>>(),
            "the last version of the busy day stays"
        );
    }

    /// Only days with a save count, so an old project keeps all it has.
    #[test]
    fn an_old_project_keeps_its_versions() {
        assert_eq!(kept(Limits::default(), &[(5, 1); 4]).len(), 4);
        assert_eq!(kept(Limits::default(), &saved(400, 1)).len(), 365);
    }

    #[test]
    fn the_oldest_go_when_there_are_too_many() {
        let limits = Limits {
            versions: Some(50),
            ..Limits::default()
        };
        assert_eq!(kept(limits, &saved(1, 51)), (0..50).collect::<Vec<_>>());
    }

    #[test]
    fn two_equal_numbers_of_days_thin_nothing() {
        let limits = Limits {
            every_version_days: 90,
            days: 90,
            ..Limits::default()
        };
        assert_eq!(kept(limits, &saved(100, 3)).len(), 270);
    }

    #[test]
    fn the_oldest_go_when_they_take_too_much_space() {
        let limits = Limits {
            megabytes: 1,
            ..Limits::default()
        };
        let versions = [(0, 600_000), (0, 300_000), (0, 300_000), (0, 1)];
        assert_eq!(kept(limits, &versions), [0, 1]);
        assert_eq!(kept(limits, &[(0, 5_000_000), (0, 1)]), [0], "the newest stays");
    }

    /// A version comes back as it was added; the same bytes again add none; two at one time are two.
    #[test]
    fn versions_are_kept_and_read_back() {
        let scratch = Scratch::new();
        let history = History::new(&scratch.0, Limits::default());
        let game = scratch.0.join("game.bas");
        assert!(history.add(&game, b"PRINT 1", Encoding::Cp437, 1000).unwrap());
        assert!(!history.add(&game, b"PRINT 1", Encoding::Cp437, 2000).unwrap());
        assert!(history.add(&game, b"PRINT 2", Encoding::Utf8, 1000).unwrap());
        let versions = history.versions(&game);
        assert_eq!(versions.iter().map(|v| v.time).collect::<Vec<_>>(), [1001, 1000]);
        assert_eq!(versions[0].read().unwrap(), b"PRINT 2");
        assert_eq!(versions[0].encoding, Encoding::Utf8);
        assert_eq!(versions[1].read().unwrap(), b"PRINT 1");
        assert!(history.versions(&scratch.0.join("other.bas")).is_empty());
    }

    #[test]
    fn a_limit_removes_the_oldest_file() {
        let scratch = Scratch::new();
        let limits = Limits {
            versions: Some(2),
            ..Limits::default()
        };
        let history = History::new(&scratch.0, limits);
        let game = scratch.0.join("game.bas");
        for n in 0..3u8 {
            history.add(&game, &[n], Encoding::Cp437, i64::from(n)).unwrap();
        }
        let left: Vec<_> = history.versions(&game).iter().map(|v| v.read().unwrap()).collect();
        assert_eq!(left, [[2], [1]]);
    }

    /// Turned off, nothing is added, and what was kept is still there.
    #[test]
    fn a_history_turned_off_adds_nothing() {
        let scratch = Scratch::new();
        let mut history = History::new(&scratch.0, Limits::default());
        let game = scratch.0.join("game.bas");
        history.add(&game, b"1", Encoding::Cp437, 1).unwrap();
        history.limits.days = 0;
        history.limits.every_version_days = 0;
        assert!(!history.add(&game, b"2", Encoding::Cp437, 2).unwrap());
        assert_eq!(history.versions(&game).len(), 1);
    }

    #[test]
    fn a_folder_that_cannot_be_written_is_an_error() {
        let scratch = Scratch::new();
        std::fs::write(scratch.0.join("history"), b"a file in the folder's place").unwrap();
        let history = History::new(&scratch.0, Limits::default());
        assert!(history.add(Path::new("a.bas"), b"1", Encoding::Cp437, 1).is_err());
    }

    #[test]
    fn a_patch_shows_the_line_that_was_deleted() {
        assert_eq!(patch("a\n", "a\n"), "");
        let patch = patch("PRINT 1\nPRINT 2\n", "PRINT 1\n");
        assert!(patch.lines().any(|line| line == "-PRINT 2"), "{patch}");
    }

    #[test]
    fn the_next_day_is_another_day() {
        let hour = 3_600_000;
        assert_eq!(day(48 * hour) - day(24 * hour), 1);
        assert_eq!(local(0).timestamp().as_millisecond(), 0);
    }
}
