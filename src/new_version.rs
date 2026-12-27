//! Whether a newer version of the IDE has been released (design D8 of the OpenSpec change `windows-installer`). GitHub is
//! asked only when the user chooses the command, and the request says nothing but the IDE's name.

use std::process::Command;
use std::sync::Arc;

/// The releases of the IDE.
pub const RELEASES: &str = "https://github.com/davidshq/qb64rust-ide/releases";

/// The longest the request may take, in seconds.
const LIMIT: &str = "15";

/// A version of three numbers.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version(u32, u32, u32);

impl Version {
    /// Reads `1.2.3`, also with a `v` before it. `None` for anything else.
    pub fn read(text: &str) -> Option<Self> {
        let text = text.trim();
        let mut numbers = text.strip_prefix('v').unwrap_or(text).split('.').map(str::parse);
        let version = Self(numbers.next()?.ok()?, numbers.next()?.ok()?, numbers.next()?.ok()?);
        numbers.next().is_none().then_some(version)
    }

    /// The version of this IDE.
    pub fn own() -> Self {
        Self::read(env!("CARGO_PKG_VERSION")).unwrap_or_default()
    }
}

impl std::fmt::Display for Version {
    /// Writes `1.2.3`.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}.{}", self.0, self.1, self.2)
    }
}

/// The latest release, `None` when there is none yet, or why it is not known.
pub type Latest = Result<Option<Version>, String>;

/// How the latest release is asked for. A test gives a stand-in.
pub type AskLatest = Arc<dyn Fn() -> Latest + Send + Sync>;

/// Asks GitHub, with Windows' own `curl`. This blocks, so it runs off the window's thread.
pub fn ask_github() -> Latest {
    #[cfg(windows)]
    let mut command = Command::new(crate::health::system_program("curl.exe"));
    #[cfg(not(windows))]
    let mut command = Command::new("curl");
    command
        // `-q` first: the user's own settings of curl stay out of it.
        .args(["-q", "--head", "--silent", "--show-error", "--max-time", LIMIT])
        .args(["--user-agent", "qb64rust-ide", "--write-out", "\n%{redirect_url}"])
        .arg(format!("{RELEASES}/latest"));
    crate::compiler::no_console_window(&mut command);
    let output = command
        .output()
        .map_err(|error| format!("curl did not start: {error}"))?;
    if !output.status.success() {
        let error = String::from_utf8_lossy(&output.stderr);
        return Err(error.trim().trim_start_matches("curl: ").to_string());
    }
    let text = String::from_utf8_lossy(&output.stdout);
    read_redirect(text.lines().last().unwrap_or_default())
}

/// Reads the address that the page of the latest release leads to: that of its tag, or that of the releases when there
/// is none.
fn read_redirect(address: &str) -> Latest {
    let address = address.trim().trim_end_matches('/');
    if address == RELEASES {
        return Ok(None);
    }
    let tag = address
        .strip_prefix(RELEASES)
        .and_then(|rest| rest.strip_prefix("/tag/"));
    match tag.and_then(Version::read) {
        Some(version) => Ok(Some(version)),
        None => Err(format!("GitHub's answer was not understood: \"{address}\"")),
    }
}

/// What the page says about the latest release, for the IDE of version `own`.
pub fn page(own: Version, latest: &Latest) -> String {
    let said = match latest {
        Ok(Some(latest)) if *latest > own => format!(
            "Version {latest} is out. You have {own}.\n\n[Open the page of version {latest}]({RELEASES}/tag/v{latest}) \
             to read what changed and to download it. Installing it keeps your settings, open files and unsaved text."
        ),
        Ok(Some(_)) => format!("You have version {own}. This is the newest version."),
        Ok(None) => format!("You have version {own}. No version has been released yet."),
        Err(why) => format!(
            "GitHub could not be asked for the newest version: {why}\n\nYou have version {own}. The versions are at \
             [{RELEASES}]({RELEASES})."
        ),
    };
    format!("# New version\n\n{said}\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The version of these words.
    fn version(text: &str) -> Version {
        Version::read(text).unwrap()
    }

    #[test]
    fn versions_compare_as_numbers() {
        assert!(version("0.10.0") > version("v0.9.0"));
        assert!(version("1.0.0") > version("0.99.99"));
        assert_eq!(version("v0.1.0").to_string(), "0.1.0");
        for text in ["", "0.1", "0.1.0.0", "0.1.0-rc1", "latest"] {
            assert_eq!(Version::read(text), None, "{text}");
        }
    }

    #[test]
    fn the_address_names_the_latest_release() {
        let tag = format!("{RELEASES}/tag/v0.2.0");
        assert_eq!(read_redirect(&tag), Ok(Some(version("0.2.0"))));
        assert_eq!(read_redirect(RELEASES), Ok(None));
        for odd in ["", "https://example.org/", &format!("{RELEASES}/tag/nightly")] {
            assert!(read_redirect(odd).is_err(), "{odd}");
        }
    }

    /// Asks GitHub for real, so it runs only when it is named: `cargo test github_answers -- --ignored --nocapture`.
    /// With the variable `HTTPS_PROXY` set to `http://127.0.0.1:9` it shows what a computer with no network gets.
    #[test]
    #[ignore = "it needs the network"]
    fn github_answers() {
        println!("{}", page(Version::own(), &ask_github()));
    }

    #[test]
    fn the_page_says_what_there_is() {
        let newer = page(version("0.1.0"), &Ok(Some(version("0.2.0"))));
        assert!(newer.contains("0.2.0 is out. You have 0.1.0"), "{newer}");
        assert!(newer.contains("/releases/tag/v0.2.0)"), "{newer}");
        for latest in ["0.9.0", "0.10.0"] {
            let same = page(version("0.10.0"), &Ok(Some(version(latest))));
            assert!(same.contains("This is the newest version"), "{same}");
        }
        assert!(page(version("0.1.0"), &Ok(None)).contains("No version has been released yet"));
        let failed = page(version("0.1.0"), &Err("Could not resolve host".into()));
        assert!(failed.contains("Could not resolve host"), "{failed}");
        assert!(failed.contains(RELEASES), "{failed}");
    }
}
