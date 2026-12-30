//! A file's bytes and its text: the encoding, the line endings, the byte order mark, and the stamp that shows whether
//! another program changed it. Nothing here knows about the window.

use std::path::{Component, Path, PathBuf};
use std::time::SystemTime;

use serde::{Deserialize, Serialize};

/// The characters of code page 437's bytes 128 to 255. Its bytes below 128 are read as they are, control characters
/// too, as QB64Rust's own table reads them.
const CP437_HIGH: &str = "\
    ÇüéâäàåçêëèïîìÄÅÉæÆôöòûùÿÖÜ¢£¥₧ƒáíóúñÑªº¿⌐¬½¼¡«»░▒▓│┤╡╢╖╕╣║╗╝╜╛┐\
    └┴┬├─┼╞╟╚╔╩╦╠═╬╧╨╤╥╙╘╒╓╫╪┘┌█▄▌▐▀αßΓπΣσµτΦΘΩδ∞φε∩≡±≥≤⌠⌡÷≈°∙·√ⁿ²■\u{a0}";

/// The three bytes a UTF-8 file may start with.
const MARK: [u8; 3] = [0xEF, 0xBB, 0xBF];

/// How much of a file is looked at for a zero byte, which no text holds.
pub const LOOKED_AT: usize = 8000;

/// The largest file that opens, in megabytes. Reading one holds the window up.
const LARGEST: u64 = 50;

/// A megabyte.
const MEGABYTE: u64 = 1024 * 1024;

/// The two encodings of a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Encoding {
    /// Code page 437, the one of DOS and QBasic.
    #[default]
    Cp437,
    /// UTF-8.
    Utf8,
}

impl Encoding {
    /// Its name for the user.
    pub fn name(self) -> &'static str {
        match self {
            Encoding::Cp437 => "Code page 437",
            Encoding::Utf8 => "UTF-8",
        }
    }

    /// Its name in the language server's messages, and in the name of a version of the history.
    pub fn id(self) -> &'static str {
        match self {
            Encoding::Cp437 => "cp437",
            Encoding::Utf8 => "utf8",
        }
    }

    /// The encoding with this [`Encoding::id`].
    pub fn from_id(id: &str) -> Option<Self> {
        [Encoding::Cp437, Encoding::Utf8].into_iter().find(|e| e.id() == id)
    }
}

/// How a file ends its lines.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Ending {
    /// LF, as on Linux and macOS.
    Lf,
    /// CR LF, as on Windows.
    CrLf,
}

impl Default for Ending {
    /// The system's own.
    fn default() -> Self {
        if cfg!(windows) { Ending::CrLf } else { Ending::Lf }
    }
}

/// How a text is written to its file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Format {
    /// The encoding.
    pub encoding: Encoding,
    /// The line ending.
    pub ending: Ending,
    /// Whether the file starts with a UTF-8 byte order mark.
    pub mark: bool,
}

/// What QB64Rust says about a file's encoding: the encoding it reads the file in, and whether anything declares it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Declared {
    /// The encoding QB64Rust reads the file in.
    pub encoding: Encoding,
    /// Whether a line of the file, the settings file or the program declares it.
    pub declared: bool,
    /// What the strings of the file's program hold; a `qb64rust` up to 0.10.0 does not say.
    pub strings: Option<Encoding>,
}

impl Declared {
    /// The server's answer to `qb64rust/declaredEncoding`; `None` for null or an answer that is not understood.
    pub fn from_answer(answer: &serde_json::Value) -> Option<Self> {
        Some(Self {
            encoding: Encoding::from_id(answer.get("encoding")?.as_str()?)?,
            declared: answer.get("by").is_some_and(|by| !by.is_null()),
            strings: answer.get("strings").and_then(|id| Encoding::from_id(id.as_str()?)),
        })
    }
}

/// What stands in for the server's answer about the file `path`. Plain text is UTF-8 whatever the settings of a program
/// say; about BASIC only the server knows.
pub fn assumed(path: &Path) -> Option<Declared> {
    (!is_basic(path)).then_some(Declared {
        encoding: Encoding::Utf8,
        declared: true,
        strings: None,
    })
}

/// The encoding to read `bytes` in: the declared one, else UTF-8 for bytes above 127 that are valid UTF-8, else code
/// page 437. Bytes that are not valid UTF-8 are never read as it.
pub fn choose_encoding(bytes: &[u8], declared: Option<Declared>) -> Encoding {
    let chosen = match declared.filter(|d| d.declared) {
        Some(declared) => declared.encoding,
        None if !bytes.is_ascii() => Encoding::Utf8,
        None => Encoding::Cp437,
    };
    if chosen == Encoding::Utf8 && std::str::from_utf8(bytes).is_err() {
        return Encoding::Cp437;
    }
    chosen
}

/// Reads `bytes` in `encoding`. The text has `\n` only: the `\r` of each `\r\n` is taken out, and the commoner ending
/// is noted. Bytes that are not valid UTF-8 are read as code page 437 whatever `encoding` says.
pub fn decode(bytes: &[u8], encoding: Encoding) -> (String, Format) {
    let mut mark = false;
    let as_utf8 = (encoding == Encoding::Utf8)
        .then(|| {
            mark = bytes.starts_with(&MARK);
            std::str::from_utf8(if mark { &bytes[MARK.len()..] } else { bytes }).ok()
        })
        .flatten();
    let (text, encoding) = match as_utf8 {
        Some(text) => (text.to_string(), Encoding::Utf8),
        None => {
            mark = false;
            let high: Vec<char> = CP437_HIGH.chars().collect();
            let read = |&byte: &u8| match byte.checked_sub(128) {
                Some(ix) => high[usize::from(ix)],
                None => char::from(byte),
            };
            (bytes.iter().map(read).collect(), Encoding::Cp437)
        }
    };
    let windows = text.matches("\r\n").count();
    let lines = text.matches('\n').count();
    let ending = match lines {
        0 => Ending::default(),
        _ if windows * 2 > lines => Ending::CrLf,
        _ if windows * 2 == lines => Ending::default(),
        _ => Ending::Lf,
    };
    let text = if windows > 0 { text.replace("\r\n", "\n") } else { text };
    (text, Format { encoding, ending, mark })
}

/// The bytes of the file `bytes`, whose text was `old`, once its text is `new`. Lines that did not change keep their
/// bytes, and the others their own ending, which may not be the one that most lines have.
pub fn encode_lines(bytes: &[u8], format: Format, old: &str, new: &str) -> Result<Vec<u8>, Unfit> {
    let mark: &[u8] = if format.mark { &MARK } else { &[] };
    let lines: Vec<&[u8]> = bytes[mark.len()..].split(|byte| *byte == b'\n').collect();
    let (old, new_lines): (Vec<&str>, Vec<&str>) = (old.split('\n').collect(), new.split('\n').collect());
    if lines.len() != old.len() || lines.len() != new_lines.len() {
        return encode(new, format);
    }
    let plain = Format { mark: false, ..format };
    let mut written = mark.to_vec();
    for (ix, line) in lines.iter().enumerate() {
        if ix > 0 {
            written.push(b'\n');
        }
        if old[ix] == new_lines[ix] {
            written.extend_from_slice(line);
            continue;
        }
        let fits = encode(new_lines[ix], plain).map_err(|unfit| Unfit { line: ix + 1, ..unfit });
        written.extend(fits?);
        if ix + 1 < lines.len() && line.ends_with(b"\r") {
            written.push(b'\r');
        }
    }
    Ok(written)
}

/// A character that an encoding does not hold, and its line, counted from 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Unfit {
    /// The character.
    pub character: char,
    /// Its line.
    pub line: usize,
}

/// The bytes of `text` in `format`, or the first character that its encoding does not hold.
pub fn encode(text: &str, format: Format) -> Result<Vec<u8>, Unfit> {
    let mut bytes = Vec::with_capacity(text.len() + text.len() / 16);
    if format.mark && format.encoding == Encoding::Utf8 {
        bytes.extend(MARK);
    }
    let high: Vec<char> = CP437_HIGH.chars().collect();
    let mut line = 1;
    for character in text.chars() {
        match character {
            '\n' => {
                line += 1;
                bytes.extend_from_slice(if format.ending == Ending::CrLf { b"\r\n" } else { b"\n" });
            }
            c if c.is_ascii() => bytes.push(c as u8),
            c if format.encoding == Encoding::Utf8 => {
                bytes.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes());
            }
            c => match high.iter().position(|h| *h == c) {
                Some(ix) => bytes.push(128 + ix as u8),
                None => return Err(Unfit { character, line }),
            },
        }
    }
    Ok(bytes)
}

/// `text` with the line `'$ENCODING:` for `encoding` put first, or put in the place of the first such line it has. A
/// line that names the encoding already leaves the text as it is.
pub fn declare(text: &str, encoding: Encoding) -> String {
    let line = match encoding {
        Encoding::Utf8 => "'$ENCODING:UTF8",
        Encoding::Cp437 => "'$ENCODING:CP437",
    };
    let mut start = 0;
    for old in text.split_inclusive('\n') {
        let content = old.trim_end_matches('\n');
        let named = content.trim().to_ascii_uppercase();
        if named
            .strip_prefix("'$ENCODING:")
            .is_some_and(|v| v == "UTF8" || v == "CP437")
        {
            if named == line {
                return text.to_string();
            }
            return format!("{}{line}{}", &text[..start], &text[start + content.len()..]);
        }
        start += old.len();
    }
    format!("{line}\n{text}")
}

/// A file's time and size, which change when another program writes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stamp {
    modified: SystemTime,
    size: u64,
}

impl Stamp {
    /// The stamp of the file at `path`, or `None` when there is none.
    pub fn of(path: &Path) -> Option<Self> {
        let data = std::fs::metadata(path).ok()?;
        Some(Self {
            modified: data.modified().ok()?,
            size: data.len(),
        })
    }

    /// The file's time in milliseconds since 1970.
    pub fn milliseconds(&self) -> i64 {
        let since = self.modified.duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default();
        i64::try_from(since.as_millis()).unwrap_or(i64::MAX)
    }
}

/// A file as it was read, with its stamp from just before, so that a change made meanwhile is noticed later.
pub struct OnDisk {
    /// The bytes.
    pub bytes: Vec<u8>,
    /// The stamp.
    pub stamp: Option<Stamp>,
}

impl OnDisk {
    /// Reads the file at `path`.
    pub fn read(path: &Path) -> std::io::Result<Self> {
        let stamp = Stamp::of(path);
        let bytes = std::fs::read(path)?;
        Ok(Self { bytes, stamp })
    }
}

/// Why a file does not open.
#[derive(Debug)]
pub enum Unopened {
    /// There is none.
    Missing,
    /// It could not be read.
    Unread(std::io::Error),
    /// It is not text.
    NotText,
    /// It is too large; its size in megabytes.
    TooLarge(u64),
}

impl Unopened {
    /// The sentence about the file `path` for the status line.
    pub fn says(&self, path: &Path) -> String {
        let (name, whole) = (name_of(path), path.display());
        match self {
            Unopened::Missing => format!("{whole} was not found"),
            Unopened::Unread(error) => format!("{whole} could not be read: {error}"),
            Unopened::NotText => format!("{name} is not a text file"),
            Unopened::TooLarge(size) => format!("{name} has {size} MB; the IDE opens files up to {LARGEST} MB"),
        }
    }
}

impl From<std::io::Error> for Unopened {
    fn from(error: std::io::Error) -> Self {
        match error.kind() {
            std::io::ErrorKind::NotFound => Unopened::Missing,
            _ => Unopened::Unread(error),
        }
    }
}

/// Reads the file at `path` to open it. One that is too large is not read, and one that is not text is refused.
pub fn read_to_open(path: &Path) -> Result<OnDisk, Unopened> {
    let size = std::fs::metadata(path)?.len();
    if size > LARGEST * MEGABYTE {
        return Err(Unopened::TooLarge(size.div_ceil(MEGABYTE)));
    }
    let file = OnDisk::read(path)?;
    if is_text(&file.bytes) {
        Ok(file)
    } else {
        Err(Unopened::NotText)
    }
}

/// The SHA-256 of `bytes`, as hexadecimal digits.
pub fn hash(bytes: &[u8]) -> String {
    use sha2::Digest as _;
    let digest = sha2::Sha256::digest(bytes);
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// A path as text that is the same for the same file: one kind of separator, no `.` and `..`, and on Windows in lower
/// case. It asks the disk nothing, so it works for a file that is gone.
pub fn path_key(path: &Path) -> String {
    let mut plain = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                plain.pop();
            }
            part => plain.push(part),
        }
    }
    let text = plain.to_string_lossy().replace('\\', "/");
    if cfg!(windows) { text.to_lowercase() } else { text }
}

/// Whether two paths name the same file.
pub fn same_path(a: &Path, b: &Path) -> bool {
    a == b || path_key(a) == path_key(b)
}

/// Where `path` is once the file or the folder `old` has become `new`; `None` when it is not that one, nor in it.
pub fn moved(path: &Path, old: &Path, new: &Path) -> Option<PathBuf> {
    let above = path.ancestors().find(|above| same_path(above, old))?;
    let rest = path.strip_prefix(above).ok()?;
    // Joining nothing would add a separator.
    Some(if rest.as_os_str().is_empty() {
        new.to_path_buf()
    } else {
        new.join(rest)
    })
}

/// A file's name without its folder, for a message.
pub fn name_of(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.to_string_lossy().into_owned(),
        |n| n.to_string_lossy().into_owned(),
    )
}

/// Whether a file is BASIC, by its ending. Any other file is plain text.
pub fn is_basic(path: &Path) -> bool {
    let endings = ["bas", "bi", "bm", "inc"];
    path.extension()
        .is_some_and(|end| endings.iter().any(|basic| end.eq_ignore_ascii_case(basic)))
}

/// Whether bytes are text: a zero byte near their start says that they are not. A program in QuickBASIC 4.5's binary
/// form has one as its second byte.
pub fn is_text(bytes: &[u8]) -> bool {
    !bytes[..bytes.len().min(LOOKED_AT)].contains(&0)
}

/// Whether a file is one that programs include, by its ending.
pub fn is_include_file(path: &Path) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("bi") || e.eq_ignore_ascii_case("bm"))
}

/// Writes a file of the IDE's own under another name and renames it over the old one, so that a crash leaves the old
/// one or the new one whole. The folder is made when it is not there.
pub fn write_whole(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write as _;
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let mut part = path.as_os_str().to_owned();
    part.push(".part");
    let part = PathBuf::from(part);
    let mut file = std::fs::File::create(&part)?;
    file.write_all(bytes)?;
    file.sync_data()?;
    drop(file);
    std::fs::rename(&part, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A format with this encoding and ending, and no mark.
    fn format(encoding: Encoding, ending: Ending) -> Format {
        Format {
            encoding,
            ending,
            mark: false,
        }
    }

    #[test]
    fn what_is_in_a_moved_folder_moves_along() {
        let to = |path: &str| moved(Path::new(path), Path::new("game/rules"), Path::new("game/law"));
        assert_eq!(to("game/rules"), Some("game/law".into()));
        assert_eq!(
            to("game/rules/army/a.bm"),
            Some(Path::new("game/law").join("army/a.bm"))
        );
        assert_eq!(to("game/rules2/a.bm"), None);
        assert_eq!(to("game"), None);
        #[cfg(windows)]
        assert_eq!(to("GAME\\Rules\\a.bm"), Some(Path::new("game/law").join("a.bm")));
    }

    /// `é` is the byte 0x82 in code page 437, and the lines have both endings.
    #[test]
    fn only_the_changed_line_gets_other_bytes() {
        let bytes = b"PRINT \"\x82\"\r\n'a\n'b\r\n'c";
        let (text, format) = decode(bytes, Encoding::Cp437);
        let new = text.replace("'a", "'aa").replace("'b", "'\u{e9}").replace("'c", "'cc");
        let written = encode_lines(bytes, format, &text, &new).ok().unwrap();
        assert_eq!(written, b"PRINT \"\x82\"\r\n'aa\n'\x82\r\n'cc");
        let unfit = encode_lines(bytes, format, &text, &text.replace("'b", "'\u{4e2d}"));
        assert_eq!(unfit.err().map(|unfit| unfit.line), Some(3));

        let bytes = b"\xef\xbb\xbf'a\n'b\n";
        let (text, format) = decode(bytes, Encoding::Utf8);
        let written = encode_lines(bytes, format, &text, &text.replace("'a", "'\u{e9}"));
        assert_eq!(written.ok().unwrap(), "\u{feff}'\u{e9}\n'b\n".as_bytes());
    }

    /// What the server answers for a declared encoding.
    fn declared(encoding: Encoding) -> Option<Declared> {
        Some(Declared {
            encoding,
            declared: true,
            strings: None,
        })
    }

    /// The table is the one of QB64Rust: `tests\cp437-high.txt` is what `qb64rust convert --to utf8` wrote for the
    /// bytes 128 to 255.
    #[test]
    fn the_table_is_the_compilers() {
        let recorded = include_str!("../tests/cp437-high.txt").trim_end_matches(['\r', '\n']);
        assert_eq!(CP437_HIGH.chars().count(), 128);
        assert_eq!(CP437_HIGH, recorded);
    }

    #[test]
    fn an_old_program_is_read_as_code_page_437() {
        let bytes = [0xC9, 0xCD, 0xBB];
        assert_eq!(choose_encoding(&bytes, None), Encoding::Cp437);
        assert_eq!(decode(&bytes, Encoding::Cp437).0, "╔═╗");
    }

    #[test]
    fn a_utf_8_file_is_read_as_it() {
        let bytes = "é".as_bytes();
        assert_eq!(bytes, [0xC3, 0xA9]);
        assert_eq!(choose_encoding(bytes, None), Encoding::Utf8);
        assert_eq!(decode(bytes, Encoding::Utf8).0, "é");
    }

    /// What is declared decides, but bytes that are not valid UTF-8 are never read as UTF-8.
    #[test]
    fn a_declaration_decides() {
        assert_eq!(choose_encoding(b"PRINT 1", None), Encoding::Cp437);
        assert_eq!(choose_encoding(b"PRINT 1", declared(Encoding::Utf8)), Encoding::Utf8);
        assert_eq!(
            choose_encoding("é".as_bytes(), declared(Encoding::Cp437)),
            Encoding::Cp437
        );
        assert_eq!(choose_encoding(&[0x82], declared(Encoding::Utf8)), Encoding::Cp437);
        let nothing = Declared::from_answer(&serde_json::json!({ "encoding": "cp437", "by": null }));
        assert_eq!(choose_encoding("é".as_bytes(), nothing), Encoding::Utf8);
        assert_eq!(Declared::from_answer(&serde_json::Value::Null), None);
    }

    /// An accent typed in an ASCII file is written in the file's encoding.
    #[test]
    fn an_accent_is_written_in_the_files_encoding() {
        assert_eq!(encode("é", format(Encoding::Utf8, Ending::Lf)).unwrap(), [0xC3, 0xA9]);
        assert_eq!(encode("é", format(Encoding::Cp437, Ending::Lf)).unwrap(), [0x82]);
    }

    /// Each of the 256 bytes, with every line ended by CR LF, is written as it was read. A CR alone stays in the text.
    #[test]
    fn every_byte_comes_back() {
        let mut bytes: Vec<u8> = (0..=255).filter(|b| *b != b'\n').collect();
        bytes.extend(b"\r\nPRINT 1\r\n");
        let (text, format) = decode(&bytes, choose_encoding(&bytes, None));
        assert_eq!(format.encoding, Encoding::Cp437);
        assert_eq!(format.ending, Ending::CrLf);
        assert_eq!(encode(&text, format).unwrap(), bytes);
    }

    #[test]
    fn a_byte_order_mark_is_kept() {
        let bytes = [&MARK[..], "PRINT \"é\"\n".as_bytes()].concat();
        let (text, format) = decode(&bytes, choose_encoding(&bytes, None));
        assert_eq!(text, "PRINT \"é\"\n");
        assert!(format.mark);
        assert_eq!(encode(&text, format).unwrap(), bytes);
        let (text, format) = decode(&bytes, Encoding::Cp437);
        assert!(text.starts_with("∩╗┐PRINT"), "{text}");
        assert_eq!(encode(&text, format).unwrap(), bytes);
    }

    #[test]
    fn line_endings_are_kept_on_new_lines_too() {
        for (bytes, more) in [(&b"a\nb\n"[..], &b"a\nb\n\n"[..]), (b"a\r\nb\r\n", b"a\r\nb\r\n\r\n")] {
            let (text, format) = decode(bytes, Encoding::Cp437);
            assert_eq!(text, "a\nb\n");
            assert_eq!(encode(&(text + "\n"), format).unwrap(), more);
        }
        let (text, format) = decode(b"a\r\nb\nc\r\n", Encoding::Cp437);
        assert_eq!(encode(&text, format).unwrap(), b"a\r\nb\r\nc\r\n", "the commoner one");
        assert_eq!(decode(b"PRINT 1", Encoding::Cp437).1.ending, Ending::default());
    }

    #[test]
    fn a_character_that_does_not_fit_is_named_with_its_line() {
        let unfit = encode("a\nb\nc 日", format(Encoding::Cp437, Ending::Lf));
        assert_eq!(
            unfit,
            Err(Unfit {
                character: '日',
                line: 3
            })
        );
        assert!(encode("日", format(Encoding::Utf8, Ending::Lf)).is_ok());
    }

    #[test]
    fn a_converted_file_declares_its_encoding_once() {
        assert_eq!(declare("PRINT 1\n", Encoding::Utf8), "'$ENCODING:UTF8\nPRINT 1\n");
        assert_eq!(
            declare("' game\n  '$encoding:cp437 \nPRINT 1\n", Encoding::Utf8),
            "' game\n'$ENCODING:UTF8\nPRINT 1\n"
        );
        assert_eq!(
            declare("'$ENCODING:CP437\nPRINT 1", Encoding::Cp437),
            "'$ENCODING:CP437\nPRINT 1"
        );
        assert_eq!(
            declare("PRINT 1 ' see '$ENCODING:UTF8", Encoding::Cp437),
            "'$ENCODING:CP437\nPRINT 1 ' see '$ENCODING:UTF8"
        );
    }

    #[test]
    fn a_files_kind_is_in_its_name() {
        for name in [
            "a.bas",
            "A.BAS",
            "b.bi",
            "b.BI",
            "c.bm",
            "c.Bm",
            "d.inc",
            "d.INC",
            "x.y/a.b.bas",
        ] {
            assert!(is_basic(Path::new(name)), "{name}");
        }
        for name in [
            "a.txt",
            "qb64rust.toml",
            "README.md",
            "README",
            "bas",
            "a.bas.bak",
            "a.bas/notes",
            "a.",
        ] {
            assert!(!is_basic(Path::new(name)), "{name}");
        }
    }

    #[test]
    fn a_zero_byte_near_the_start_is_no_text() {
        assert!(is_text(b""));
        assert!(is_text("PRINT \"╔═╗\"".as_bytes()));
        assert!(!is_text(b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR"));
        // How `QCARDS.BAS` of QuickBASIC 4.5 starts, which was saved in its binary form.
        assert!(!is_text(&[0xFC, 0x00, 0x01, 0x00, 0x0C, 0x00, 0x81, 0x01]));
        let zero_at = |at: usize| [vec![b'a'; at], vec![0]].concat();
        assert!(!is_text(&zero_at(LOOKED_AT - 1)));
        assert!(is_text(&zero_at(LOOKED_AT)));
    }

    /// Plain text with ASCII only is UTF-8 too, and bytes that are not valid UTF-8 are code page 437 all the same.
    #[test]
    fn plain_text_is_utf_8() {
        let plain = assumed(Path::new("notes.txt"));
        assert_eq!(choose_encoding(b"title", plain), Encoding::Utf8);
        assert_eq!(choose_encoding("é".as_bytes(), plain), Encoding::Utf8);
        assert_eq!(choose_encoding(&[0x82], plain), Encoding::Cp437);
        assert_eq!(assumed(Path::new("a.bas")), None);
    }

    #[test]
    fn one_file_has_one_key() {
        assert!(same_path(Path::new("a/b/../c.bas"), Path::new("a/./c.bas")));
        assert!(!same_path(Path::new("a/c.bas"), Path::new("b/c.bas")));
        #[cfg(windows)]
        assert!(same_path(Path::new("C:\\Games\\A.bas"), Path::new("c:/games/a.BAS")));
    }
}
