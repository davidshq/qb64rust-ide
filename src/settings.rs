//! The IDE's own settings, in the file `settings.json` of its data folder (the OpenSpec change `look-and-settings`).
//! Nothing here knows about the window. The form that changes them is in `settings_form.rs`.

use std::path::Path;

use serde_json::{Map, Value, json};

use crate::files::write_whole;
use crate::history::Limits;

/// The settings file in the IDE's data folder.
pub const SETTINGS_FILE: &str = "settings.json";

/// The smallest and the largest size of the text.
pub const TEXT_SIZES: std::ops::RangeInclusive<u64> = 8..=48;

/// The two values of the setting for the lines that include a renamed file.
const LINES_ASK: &str = "ask";
const LINES_ALWAYS: &str = "always";

/// The colors of the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Colors {
    /// Light or dark, as the system is.
    #[default]
    System,
    /// Dark on light.
    Light,
    /// Light on dark.
    Dark,
    /// Light on blue, as QuickBASIC and QB64's own IDE.
    ClassicBlue,
}

impl Colors {
    /// All of them, in the order of the form.
    pub const ALL: [Colors; 4] = [Colors::System, Colors::Light, Colors::Dark, Colors::ClassicBlue];

    /// The name in `settings.json`.
    pub fn id(self) -> &'static str {
        match self {
            Colors::System => "system",
            Colors::Light => "light",
            Colors::Dark => "dark",
            Colors::ClassicBlue => "blue",
        }
    }

    /// The name in the form.
    pub fn name(self) -> &'static str {
        match self {
            Colors::System if cfg!(windows) => "As Windows",
            Colors::System => "As the system",
            Colors::Light => "Light",
            Colors::Dark => "Dark",
            Colors::ClassicBlue => "Classic blue",
        }
    }
}

/// What the user can set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Settings {
    /// The colors of the window.
    pub colors: Colors,
    /// The size of the code's text, in pixels before the system's own scale.
    pub text_size: u64,
    /// Whether the toolbar is shown.
    pub toolbar: bool,
    /// Whether each line is laid out as the cursor leaves it.
    pub tidy_lines: bool,
    /// Whether the lines that include a renamed file are changed without asking.
    pub include_lines: bool,
    /// What the history keeps.
    pub history: Limits,
}

impl Default for Settings {
    /// What holds without a setting.
    fn default() -> Self {
        Self {
            colors: Colors::System,
            text_size: 13,
            toolbar: true,
            tidy_lines: false,
            include_lines: false,
            history: Limits::default(),
        }
    }
}

impl Settings {
    /// The settings in the data folder `data`, and what is wrong in them.
    pub fn open(data: &Path) -> (Self, Vec<String>) {
        match std::fs::read_to_string(data.join(SETTINGS_FILE)) {
            Ok(text) => Self::read(&text),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => (Self::default(), Vec::new()),
            Err(error) => (Self::default(), vec![unreadable(&error)]),
        }
    }

    /// The settings in the text of `settings.json`, and what is wrong in it. A setting that is wrong counts as not given.
    pub fn read(text: &str) -> (Self, Vec<String>) {
        let file: Value = match serde_json::from_str(text) {
            Ok(file) => file,
            Err(error) => return (Self::default(), vec![unreadable(&error)]),
        };
        let mut wrong = Vec::new();
        let mut settings = Self::default();
        let look = &file["look"];
        if !look["colors"].is_null() {
            match Colors::ALL.iter().find(|colors| look["colors"] == colors.id()) {
                Some(colors) => settings.colors = *colors,
                None => wrong.push(refused(
                    "colors",
                    "\"system\", \"light\", \"dark\" or \"blue\"",
                    &look["colors"],
                )),
            }
        }
        if !look["text_size"].is_null() {
            match look["text_size"].as_u64().filter(|size| TEXT_SIZES.contains(size)) {
                Some(size) => settings.text_size = size,
                None => {
                    let range = format!("a whole number from {} to {}", TEXT_SIZES.start(), TEXT_SIZES.end());
                    wrong.push(refused("text_size", &range, &look["text_size"]));
                }
            }
        }
        match &look["toolbar"] {
            Value::Null => {}
            Value::Bool(on) => settings.toolbar = *on,
            other => wrong.push(refused("toolbar", "true or false", other)),
        }
        match &file["typing"]["tidy_lines"] {
            Value::Null => {}
            Value::Bool(on) => settings.tidy_lines = *on,
            other => wrong.push(refused("tidy_lines", "true or false", other)),
        }
        match &file["files"]["include_lines"] {
            Value::Null => {}
            value if *value == LINES_ASK => {}
            value if *value == LINES_ALWAYS => settings.include_lines = true,
            other => wrong.push(refused("include_lines", "\"ask\" or \"always\"", other)),
        }
        settings.history = Limits::read(&file["history"], &mut wrong);
        (settings, wrong)
    }

    /// The settings as `settings.json` holds them: the group, the key and the value of each.
    fn values(&self) -> [(&'static str, &'static str, Value); 9] {
        let history = &self.history;
        let include_lines = if self.include_lines { LINES_ALWAYS } else { LINES_ASK };
        [
            ("look", "colors", json!(self.colors.id())),
            ("look", "text_size", json!(self.text_size)),
            ("look", "toolbar", json!(self.toolbar)),
            ("typing", "tidy_lines", json!(self.tidy_lines)),
            ("files", "include_lines", json!(include_lines)),
            ("history", "every_version_days", json!(history.every_version_days)),
            ("history", "days", json!(history.days)),
            ("history", "versions", json!(history.versions)),
            ("history", "megabytes", json!(history.megabytes)),
        ]
    }

    /// Writes what differs from `before` to the file in `data`. Everything else in it stays: what another window of the
    /// IDE wrote, and what a later version of it knows. A file that cannot be read is not written over.
    pub fn keep(&self, before: &Self, data: &Path) -> Result<(), String> {
        let before = before.values();
        self.write(data, |ix, new, _| *new != before[ix].2)
    }

    /// Writes the first settings over all that the file in `data` has, a value that could not be used among them.
    pub fn reset(data: &Path) -> Result<(), String> {
        Self::default().write(data, |_, _, kept| kept.is_some())
    }

    /// Writes the settings that `which` chooses, by the number, the value and what the file has.
    fn write(&self, data: &Path, which: impl Fn(usize, &Value, Option<&Value>) -> bool) -> Result<(), String> {
        let path = data.join(SETTINGS_FILE);
        let mut file = match std::fs::read_to_string(&path) {
            Ok(text) => serde_json::from_str(&text).map_err(|error| not_kept(&error))?,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Map::new(),
            Err(error) => return Err(not_kept(&error)),
        };
        for (ix, (group, key, new)) in self.values().into_iter().enumerate() {
            if !which(ix, &new, file.get(group).and_then(|group| group.get(key))) {
                continue;
            }
            let group = file.entry(group).or_insert_with(|| json!({}));
            if !group.is_object() {
                *group = json!({});
            }
            group[key] = new;
        }
        let text = serde_json::to_string_pretty(&file).map_err(|error| not_kept(&error))? + "\n";
        write_whole(&path, text.as_bytes()).map_err(|error| not_kept(&error))
    }
}

/// A setting whose value is not what it must be.
pub fn refused(key: &str, must_be: &str, value: &Value) -> String {
    format!("{SETTINGS_FILE}: `{key}` must be {must_be}, not {value}; its default is used")
}

/// The file could not be read at the start.
fn unreadable(error: &dyn std::fmt::Display) -> String {
    format!("{SETTINGS_FILE} could not be read ({error}); its defaults are used")
}

/// A change that could not be written.
fn not_kept(error: &dyn std::fmt::Display) -> String {
    format!("This holds until the IDE closes: {SETTINGS_FILE} could not be written ({error})")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::window_tests::Scratch;

    #[test]
    fn a_wrong_setting_is_named_and_the_others_hold() {
        let (settings, wrong) = Settings::read(
            r#"{ "look": { "colors": "pink", "text_size": 20 }, "history": { "versions": "many", "days": 100 } }"#,
        );
        assert_eq!((settings.colors, settings.text_size), (Colors::System, 20));
        assert_eq!((settings.history.versions, settings.history.days), (None, 100));
        assert_eq!(wrong.len(), 2, "{wrong:?}");
        assert!(wrong[0].contains("`colors`") && wrong[1].contains("`versions`"));
        for text in [
            "{ broken",
            r#"{ "look": { "text_size": 200 } }"#,
            r#"{ "history": { "days": -1 } }"#,
        ] {
            let (settings, wrong) = Settings::read(text);
            assert_eq!((settings, wrong.len()), (Settings::default(), 1), "{text}");
        }
        for text in ["{}", "[]", r#"{ "history": { "versions": null } }"#] {
            assert_eq!(Settings::read(text), (Settings::default(), vec![]), "{text}");
        }
    }

    #[test]
    fn a_file_without_the_key_shows_the_toolbar() {
        let toolbar = |text: &str| Settings::read(text).0.toolbar;
        assert!(toolbar(r#"{ "look": { "colors": "dark" } }"#));
        assert!(!toolbar(r#"{ "look": { "toolbar": false } }"#));
    }

    #[test]
    fn a_file_without_the_key_asks_about_the_lines() {
        let always = |text: &str| Settings::read(text).0.include_lines;
        assert!(!always("{}") && !always(r#"{ "files": { "include_lines": "ask" } }"#));
        assert!(always(r#"{ "files": { "include_lines": "always" } }"#));
        let (settings, wrong) = Settings::read(r#"{ "files": { "include_lines": true } }"#);
        assert!(!settings.include_lines && wrong[0].contains("`include_lines`"));
    }

    #[test]
    fn only_what_was_changed_is_written() {
        let scratch = Scratch::new();
        let file = scratch.0.join(SETTINGS_FILE);
        std::fs::write(
            &file,
            r#"{ "later": 1, "history": { "days": 100 }, "look": { "colors": "dark" } }"#,
        )
        .unwrap();
        let (before, _) = Settings::open(&scratch.0);
        let after = Settings {
            text_size: 20,
            ..before
        };
        after.keep(&before, &scratch.0).unwrap();
        let written: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
        let expected = json!({ "later": 1, "history": { "days": 100 }, "look": { "colors": "dark", "text_size": 20 } });
        assert_eq!(written, expected);
        assert_eq!(Settings::open(&scratch.0), (after, vec![]));
    }

    #[test]
    fn a_reset_takes_a_wrong_value_away() {
        let scratch = Scratch::new();
        let path = scratch.0.join(SETTINGS_FILE);
        std::fs::write(&path, r#"{ "look": { "colors": "purple" }, "later": 1 }"#).unwrap();
        Settings::reset(&scratch.0).unwrap();
        assert_eq!(Settings::open(&scratch.0), (Settings::default(), vec![]));
        let file: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(file, json!({ "look": { "colors": "system" }, "later": 1 }));
    }

    #[test]
    fn a_file_that_cannot_be_read_is_not_written_over() {
        let scratch = Scratch::new();
        let file = scratch.0.join(SETTINGS_FILE);
        std::fs::write(&file, "{ \"look\": ").unwrap();
        let after = Settings {
            colors: Colors::Dark,
            ..Settings::default()
        };
        assert!(after.keep(&Settings::default(), &scratch.0).is_err());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "{ \"look\": ");
    }
}
