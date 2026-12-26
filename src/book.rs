//! The help as a book: QB64Rust's language reference and its guide, read from their folders. It makes the contents, the
//! index and the lists of what a search found as pages of their own, follows links, and finds the examples of a page
//! (the OpenSpec change `help-and-learning`).

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use serde_json::Value;

/// The address of the page with the contents.
pub const CONTENTS: &str = "help:contents";
/// The address of the page with every word.
pub const INDEX: &str = "help:index";
/// The address of the page with the words by area.
pub const AREAS: &str = "help:areas";

/// The addresses that do something with an example of the page, each followed by the example's number.
const RUN: &str = "help:run/";
const OPEN: &str = "help:open/";
const PUT: &str = "help:put/";

/// Where QB64Rust's documents are on the web, for a link to one that is not installed.
const WEB: &str = "https://github.com/davidshq/QB64Rust/blob/main/docs/";

/// The most pages a search lists.
const MOST_FOUND: usize = 60;

/// A program shown on a page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Example {
    /// Its text.
    pub code: String,
    /// Whether it is a whole program. A few lines out of one cannot run.
    pub whole: bool,
    /// Whether it is written for the edition `next`, which a project file beside it has to say.
    pub next: bool,
}

/// What to do with an example.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Use {
    /// Build it and start it.
    Run,
    /// Show it as a new program.
    Open,
    /// Put it into the program in front.
    Put,
}

/// Where a link leads.
#[derive(Debug, PartialEq, Eq)]
pub enum Target {
    /// A page of the help, and the heading in it.
    Page(String, Option<String>),
    /// An example of the page shown, by its number.
    Example(Use, usize),
    /// An address of the web.
    Web(String),
}

/// A page, ready to be shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page {
    /// Its address: its file under the book's folder, with `/`, or one of [`CONTENTS`], [`INDEX`] and [`AREAS`].
    pub address: String,
    /// Its first heading.
    pub title: String,
    /// Its text, Markdown.
    pub text: String,
    /// The programs on it, in order.
    pub examples: Vec<Example>,
}

/// The help on this computer.
#[derive(Debug, Clone, Default)]
pub struct Book {
    /// The folder that holds `reference` and `guide`.
    root: Option<PathBuf>,
}

/// The text of a page, for the search.
pub struct Searched {
    address: String,
    title: String,
    text: String,
    /// The text in lower case.
    lower: String,
}

impl Book {
    /// The book that the folder of the reference's pages of words belongs to.
    pub fn of(entries: Option<&Path>) -> Self {
        let root = entries.and_then(|entries| Some(entries.parent()?.parent()?.to_path_buf()));
        Self { root }
    }

    /// The file of an address, if there is one.
    fn file(&self, address: &str) -> Option<PathBuf> {
        let path = self.root.as_ref()?.join(address);
        (address.ends_with(".md") && path.is_file()).then_some(path)
    }

    /// The text of a file under the book's folder; empty when it cannot be read.
    fn read(&self, name: &str) -> String {
        let read = self
            .root
            .as_ref()
            .and_then(|root| std::fs::read_to_string(root.join(name)).ok());
        read.unwrap_or_default().replace("\r\n", "\n")
    }

    /// The page at an address, or `None` when it is not on this computer.
    pub fn page(&self, address: &str) -> Option<Page> {
        let made = match address {
            CONTENTS => Some(self.contents()),
            INDEX => Some(self.index()),
            AREAS => Some(self.areas()),
            _ => None,
        };
        if let Some(text) = made {
            return Some(Page {
                address: address.to_string(),
                title: title_of(&text),
                text,
                examples: Vec::new(),
            });
        }
        self.file(address)?;
        let (text, examples) = with_examples(&self.read(address));
        Some(Page {
            address: address.to_string(),
            title: title_of(&text),
            text,
            examples,
        })
    }

    /// The page of a word, from the address on the web that the language server gives.
    pub fn page_of_word(&self, url: &str) -> Option<Page> {
        let name = url.trim_end_matches('/').rsplit('/').next()?;
        self.page(&format!("reference/entries/{name}.md"))
    }

    /// Where a link on the page `from` leads.
    pub fn target(&self, from: &str, link: &str) -> Target {
        for (prefix, what) in [(RUN, Use::Run), (OPEN, Use::Open), (PUT, Use::Put)] {
            if let Some(number) = link.strip_prefix(prefix).and_then(|n| n.parse().ok()) {
                return Target::Example(what, number);
            }
        }
        if link.starts_with("help:") {
            return Target::Page(link.to_string(), None);
        }
        if link.contains("://") || link.starts_with("mailto:") {
            return Target::Web(link.to_string());
        }
        let (path, heading) = link.split_once('#').unwrap_or((link, ""));
        let heading = (!heading.is_empty()).then(|| heading.to_string());
        if path.is_empty() {
            return Target::Page(from.to_string(), heading);
        }
        let folder = from.rsplit_once('/').map_or("", |(folder, _)| folder);
        let address = joined(folder, path);
        if self.file(&address).is_some() {
            return Target::Page(address, heading);
        }
        let heading = heading.map_or(String::new(), |heading| format!("#{heading}"));
        Target::Web(format!("{WEB}{address}{heading}"))
    }

    /// The file of a picture on the page `from`.
    pub fn picture(&self, from: &str, link: &str) -> Option<PathBuf> {
        let folder = from.rsplit_once('/').map_or("", |(folder, _)| folder);
        let path = self.root.as_ref()?.join(joined(folder, link));
        path.is_file().then_some(path)
    }

    /// The contents: the guide, the reference's chapters and its lists.
    fn contents(&self) -> String {
        let guide = self.read("guide/README.md");
        let reference = self.read("reference/README.md");
        let mut out = String::from("# Contents\n\n");
        if guide.is_empty() && reference.is_empty() {
            let _ = writeln!(
                out,
                "The pages of the help were not found on this computer. They are on the web: \
                 [the guide]({WEB}guide/README.md) and [the language reference]({WEB}reference/README.md)."
            );
            return out;
        }
        let _ = writeln!(
            out,
            "- [Every word, A to Z]({INDEX})\n- [Words by what they do]({AREAS})\n"
        );
        for heading in ["The tutorial", "The cookbook", "Topic guides"] {
            if let Some(section) = section(&guide, heading) {
                let _ = writeln!(out, "## {heading}\n\n{}\n", rebased(section, "guide/"));
            }
        }
        if let Some(chapters) = section(&reference, "Chapters") {
            let _ = writeln!(out, "## The language\n\n{}\n", rebased(chapters, "reference/"));
        }
        let more = self.files_in("reference");
        if !more.is_empty() {
            out.push_str("## Lists, and coming from another BASIC\n\n");
            for address in more {
                let _ = writeln!(out, "- [{}]({address})", title_of(&self.read(&address)));
            }
        }
        out
    }

    /// The words by what they do, as the reference's own index has them.
    fn areas(&self) -> String {
        let reference = self.read("reference/README.md");
        let areas = section(&reference, "By area").map_or(String::new(), |areas| rebased(areas, "reference/"));
        format!("# Words by what they do\n\n[Contents]({CONTENTS})\n\n{areas}\n")
    }

    /// Every word with its page. A word covered on another word's page is here too.
    fn index(&self) -> String {
        let mut letters: BTreeMap<char, Vec<(String, String)>> = BTreeMap::new();
        for (word, address) in self.words() {
            let plain = word.trim_start_matches(['_', '$']);
            let letter = plain.chars().next().unwrap_or('_');
            letters.entry(letter).or_default().push((word, address));
        }
        let mut out = format!(
            "# Every word, A to Z\n\n[Contents]({CONTENTS})\n\nThe `_` or `$` that a word starts with does not count: \
             `_PUTIMAGE` is under P.\n"
        );
        for (letter, mut words) in letters {
            words.sort_by_key(|(word, _)| word.trim_start_matches(['_', '$']).to_string());
            let links: Vec<String> = words
                .iter()
                .map(|(word, address)| format!("[{}]({address})", escaped(word)))
                .collect();
            let _ = write!(out, "\n## {letter}\n\n{}\n", links.join(", "));
        }
        out
    }

    /// Every word and the address of its page: from the reference's list of words, else from the pages' headings.
    pub fn words(&self) -> Vec<(String, String)> {
        let list: Value = serde_json::from_str(&self.read("reference/inventory.json")).unwrap_or_default();
        let listed = list.get("words").and_then(Value::as_array).into_iter().flatten();
        let words: Vec<(String, String)> = listed
            .filter_map(|word| {
                let page = word.get("page")?.as_str()?;
                let word = word.get("word")?.as_str()?.to_string();
                Some((word, format!("reference/entries/{page}.md")))
            })
            .collect();
        if !words.is_empty() {
            return words;
        }
        self.files_in("reference/entries")
            .into_iter()
            .map(|address| (title_of(&self.read(&address)), address))
            .collect()
    }

    /// The addresses of the pages in a folder of the book, but for its README, in order.
    fn files_in(&self, folder: &str) -> Vec<String> {
        let Some(root) = &self.root else { return Vec::new() };
        let entries = std::fs::read_dir(root.join(folder)).into_iter().flatten().flatten();
        let mut names: Vec<String> = entries
            .filter_map(|entry| entry.file_name().into_string().ok())
            .filter(|name| name.ends_with(".md") && name != "README.md")
            .map(|name| format!("{folder}/{name}"))
            .collect();
        names.sort();
        names
    }

    /// The text of every page, for [`found`]: the guide's first, then the chapters, the lists and the words.
    pub fn searched(&self) -> Vec<Searched> {
        let folders = [
            "guide/tutorial",
            "guide/cookbook",
            "guide/topics",
            "reference/chapters",
            "reference",
            "reference/entries",
        ];
        let pages = folders.iter().flat_map(|folder| self.files_in(folder));
        pages
            .map(|address| {
                let text = without_comments(&self.read(&address));
                Searched {
                    title: title_of(&text),
                    lower: text.to_lowercase(),
                    address,
                    text,
                }
            })
            .collect()
    }
}

/// The page with what a search for `typed` found: the words, then the pages, each with a line that has it.
pub fn found(typed: &str, words: &[(String, String)], pages: &[Searched]) -> Page {
    let typed = typed.trim();
    let wanted = typed.to_lowercase();
    let mut out = format!("# Search: {}\n", escaped(typed));
    let mut hits: Vec<&(String, String)> = words
        .iter()
        .filter(|(word, _)| word.to_lowercase().contains(&wanted))
        .collect();
    // The word itself first, then those that start with it.
    hits.sort_by_key(|(word, _)| {
        let word = word.to_lowercase();
        let plain = word.trim_start_matches(['_', '$']);
        (
            word != wanted && plain != wanted,
            !plain.starts_with(&wanted),
            word.clone(),
        )
    });
    if !hits.is_empty() {
        let links: Vec<String> = hits
            .iter()
            .take(MOST_FOUND)
            .map(|(word, address)| format!("[{}]({address})", escaped(word)))
            .collect();
        let _ = write!(out, "\n## Words\n\n{}\n", links.join(", "));
    }
    let terms: Vec<&str> = wanted.split_whitespace().collect();
    let mut matching: Vec<(&Searched, usize)> = pages
        .iter()
        .filter(|page| terms.iter().all(|term| page.lower.contains(term)))
        .map(|page| {
            let title = page.title.to_lowercase();
            let rank = if title.contains(&wanted) {
                0
            } else if terms.iter().all(|term| title.contains(term)) {
                1
            } else if page.lower.contains(&wanted) {
                2
            } else {
                3
            };
            (page, rank)
        })
        .collect();
    matching.sort_by_key(|(_, rank)| *rank);
    if !matching.is_empty() {
        out.push_str("\n## Pages\n\n");
        for (page, _) in matching.iter().take(MOST_FOUND) {
            let _ = write!(out, "- [{}]({})", escaped(&page.title), page.address);
            if let Some(line) = line_with(page, &wanted, &terms) {
                let _ = write!(out, ": {}", escaped(&line));
            }
            out.push('\n');
        }
        if matching.len() > MOST_FOUND {
            let _ = write!(
                out,
                "\n{} more pages have it. Type more to find fewer.\n",
                matching.len() - MOST_FOUND
            );
        }
    }
    if hits.is_empty() && matching.is_empty() {
        out.push_str("\nNothing in the help has this.\n");
    }
    Page {
        address: String::new(),
        title: "Search".into(),
        text: out,
        examples: Vec::new(),
    }
}

/// The address of the first page that a page links to, as Enter in the search box opens it.
pub fn first_link(page: &Page) -> Option<&str> {
    let start = page.text.find("](")? + 2;
    let end = page.text[start..].find(')')? + start;
    Some(&page.text[start..end])
}

/// The first line of a page with what was typed, else with one of its words, without its Markdown. The heading is left
/// out, since the list shows it.
fn line_with(page: &Searched, wanted: &str, terms: &[&str]) -> Option<String> {
    let lines = || page.text.lines().zip(page.lower.lines()).skip(1);
    let with = |what: &str| lines().find(|(_, lower)| lower.contains(what)).map(|(line, _)| line);
    let line = with(wanted).or_else(|| terms.iter().find_map(|term| with(term)))?;
    let line = plain(line);
    let line = line.trim().trim_start_matches(['-', '#', '>', '|']).trim();
    (!line.is_empty()).then(|| line.to_string())
}

/// A line without the marks of links and code.
fn plain(line: &str) -> String {
    let mut out = String::new();
    let mut rest = line;
    while let Some(at) = rest.find(['[', ']', '`']) {
        let mark = rest.as_bytes()[at];
        let before = &rest[..at];
        // A picture is a link with a sign before it.
        out.push_str(if mark == b'[' {
            before.strip_suffix('!').unwrap_or(before)
        } else {
            before
        });
        rest = &rest[at + 1..];
        if mark == b']'
            && let Some(link) = rest.strip_prefix('(')
            && let Some(end) = link.find(')')
        {
            rest = &link[end + 1..];
        }
    }
    out + rest
}

/// Text that Markdown shows as it is.
fn escaped(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if c.is_ascii_punctuation() {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// A page's first heading, without the marks of code.
fn title_of(text: &str) -> String {
    let heading = text.lines().find_map(|line| line.strip_prefix("# "));
    plain(heading.unwrap_or("Help")).trim().to_string()
}

/// The text under the heading `## <heading>`, up to the next one of its kind.
fn section<'a>(text: &'a str, heading: &str) -> Option<&'a str> {
    let start = text.find(&format!("\n## {heading}\n"))? + heading.len() + 5;
    let end = text[start..].find("\n## ").map_or(text.len(), |end| start + end);
    Some(text[start..end].trim())
}

/// A text whose links go from the folder `folder`, as it is on a page outside it.
fn rebased(text: &str, folder: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find("](") {
        let (before, after) = rest.split_at(at + 2);
        out.push_str(before);
        let link = after.split(')').next().unwrap_or("");
        if !link.contains("://") && !link.starts_with(['#']) && !link.starts_with("help:") {
            out.push_str(folder);
        }
        rest = after;
    }
    out + rest
}

/// `path` from the folder `folder`, both with `/`, with every `..` taken out. It never leaves the book's folder.
fn joined(folder: &str, path: &str) -> String {
    let mut parts: Vec<&str> = folder.split('/').filter(|part| !part.is_empty()).collect();
    for part in path.split(['/', '\\']) {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            // A drive's letter would leave the folder too.
            part if part.contains(':') => return String::new(),
            part => parts.push(part),
        }
    }
    parts.join("/")
}

/// A heading as a link names it: in lower case, with `-` for a blank and without other signs.
fn slug(heading: &str) -> String {
    plain(heading)
        .trim()
        .chars()
        .filter_map(|c| match c {
            ' ' => Some('-'),
            c if c.is_alphanumeric() || c == '-' || c == '_' => Some(c.to_ascii_lowercase()),
            _ => None,
        })
        .collect()
}

/// The bytes of the text of the heading that a link names with `#…`.
pub fn heading_at(text: &str, name: &str) -> Option<std::ops::Range<usize>> {
    let mut start = 0;
    let mut code = false;
    for line in text.split_inclusive('\n') {
        code ^= line.starts_with("```");
        let heading = line.trim_start_matches('#');
        let marks = line.len() - heading.len();
        if !code && marks > 0 && heading.starts_with(' ') && slug(heading) == name {
            return Some(start + marks + 1..start + line.trim_end().len());
        }
        start += line.len();
    }
    None
}

/// Whether a line is one of the comments that the reference keeps under its rules, or around its written parts.
fn is_comment(line: &str) -> bool {
    line.trim_start().starts_with("<!--")
}

/// A page's text without its comments.
fn without_comments(text: &str) -> String {
    let lines: Vec<&str> = text.lines().filter(|line| !is_comment(line)).collect();
    lines.join("\n")
}

/// A page's text without its comments and with links under each program, and the programs. A program is whole when
/// it stands alone in a part that QB64Rust's tools wrote from a program that they run.
fn with_examples(text: &str) -> (String, Vec<Example>) {
    let mut lines: Vec<String> = Vec::new();
    let mut examples: Vec<Example> = Vec::new();
    // The lines where the links of the examples go.
    let mut places: Vec<usize> = Vec::new();
    // The part being read: its kind, its first example, and whether it shows more files than programs.
    let mut part: Option<(String, usize, bool)> = None;
    let mut code: Option<Vec<&str>> = None;
    for line in text.lines() {
        if is_comment(line) && code.is_none() {
            let line = line.trim();
            if let Some(kind) = line.strip_prefix("<!-- begin generated: ") {
                let kind = kind.split([':', ' ']).next().unwrap_or("").to_string();
                part = Some((kind, examples.len(), false));
            } else if line.starts_with("<!-- end generated")
                && let Some((kind, first, files)) = part.take()
            {
                let shows = ["example", "recipe", "tutorial", "topic"].contains(&kind.as_str());
                if shows && !files && examples.len() == first + 1 {
                    examples[first].whole = true;
                    examples[first].next = kind == "topic";
                }
            }
            continue;
        }
        lines.push(line.to_string());
        match &mut code {
            Some(program) if line.starts_with("```") => {
                examples.push(Example {
                    code: program.join("\n") + "\n",
                    whole: false,
                    next: false,
                });
                places.push(lines.len());
                code = None;
            }
            Some(program) => program.push(line),
            None if line == "```qb64" => code = Some(Vec::new()),
            None if line == "```toml" => {
                if let Some((_, _, files)) = &mut part {
                    *files = true;
                }
            }
            None => {}
        }
    }
    for (number, place) in places.into_iter().enumerate().rev() {
        let mut links = String::new();
        if examples[number].whole {
            let _ = write!(
                links,
                "[▶ Run this example]({RUN}{number})  ·  [Open as a new program]({OPEN}{number})  ·  "
            );
        }
        let _ = write!(links, "[Put it in my program]({PUT}{number})");
        lines.splice(place..place, [String::new(), links, String::new()]);
    }
    (lines.join("\n"), examples)
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::window_tests::Scratch;

    /// The guide's and the reference's index, a chapter, a page and the list of words, small.
    const FILES: [(&str, &str); 9] = [
        (
            "guide/README.md",
            "# The guide\n\nText.\n\n## The tutorial\n\nTen chapters.\n\n1. [Your first program](tutorial/01-first.md): \
             `PRINT`.\n\n## Topic guides\n\n- [Sound](topics/sound.md): notes.\n\n## The cookbook\n\n### Files\n\n- \
             [Read a file](cookbook/read.md): all of it.\n",
        ),
        (
            "guide/tutorial/01-first.md",
            "# 1. Your first program\n\n![A maze](maze.png)\n\nSee [`PRINT`](../../reference/entries/print.md) and the \
             [manual](../../MANUAL.md).\n\n<!-- begin generated: tutorial:c01 -->\n```qb64\nPRINT \
             \"Hello!\"\nEND\n```\n\nOutput:\n\n```text\nHello!\n```\n<!-- end generated -->\n",
        ),
        (
            "guide/topics/sound.md",
            "# Sound\n\n<!-- begin generated: topic:s -->\n```qb64\nBEEP\n```\n<!-- end generated -->\n\n<!-- begin \
             generated: topic:two -->\n```qb64\nIMPORT a\n```\n```qb64\nMODULE a\n```\n<!-- end generated -->\n",
        ),
        (
            "guide/cookbook/read.md",
            "# Read a file\n\nOpen it, then read each line.\n",
        ),
        (
            "reference/README.md",
            "# QB64Rust language reference\n\n## Chapters\n\nHow it works.\n\n- [Files](chapters/file-io.md)\n\n## By \
             area\n\n- **Text**: [PRINT](entries/print.md)\n",
        ),
        (
            "reference/chapters/file-io.md",
            "# Files\n\n## Opening a file\n\n`OPEN` opens one.\n",
        ),
        ("reference/glossary.md", "# Glossary\n\nWords.\n"),
        (
            "reference/entries/print.md",
            "# PRINT\n\nWrites *text*, see [`OPEN`](../chapters/file-io.md#opening-a-file).\n<!-- src: x -->\n\n```qb64\nPRINT \
             1\n```\n",
        ),
        (
            "reference/inventory.json",
            r#"{"words":[{"word":"PRINT","page":"print"},{"word":"_PUTIMAGE","page":"_putimage"},
               {"word":"LPRINT","page":"print"}]}"#,
        ),
    ];

    /// Writes the small book's files into a folder.
    pub fn fill(folder: &Path) {
        for (name, text) in FILES {
            let path = folder.join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
    }

    /// A small book in a scratch folder.
    fn book() -> (Scratch, Book) {
        let scratch = Scratch::new();
        fill(&scratch.0);
        let book = Book::of(Some(&scratch.0.join("reference").join("entries")));
        (scratch, book)
    }

    #[test]
    fn the_contents_link_to_the_guide_and_the_reference() {
        let (_scratch, book) = book();
        let page = book.page(CONTENTS).unwrap();
        assert_eq!(page.title, "Contents");
        for link in [
            "[Every word, A to Z](help:index)",
            "[Your first program](guide/tutorial/01-first.md)",
            "[Sound](guide/topics/sound.md)",
            "### Files\n\n- [Read a file](guide/cookbook/read.md)",
            "[Files](reference/chapters/file-io.md)",
            "- [Glossary](reference/glossary.md)",
        ] {
            assert!(page.text.contains(link), "{link} in {}", page.text);
        }
        let areas = book.page(AREAS).unwrap();
        assert!(areas.text.contains("**Text**: [PRINT](reference/entries/print.md)"));
    }

    #[test]
    fn the_index_sorts_words_without_their_first_sign() {
        let (_scratch, book) = book();
        let text = book.page(INDEX).unwrap().text;
        let at = |what: &str| text.find(what).unwrap_or_else(|| panic!("{what} in {text}"));
        assert!(at("[LPRINT](reference/entries/print.md)") < at("## P\n"));
        assert!(at("[PRINT]") < at(r"[\_PUTIMAGE](reference/entries/_putimage.md)"));
    }

    #[test]
    fn without_a_list_of_words_the_pages_headings_are_the_index() {
        let (scratch, book) = book();
        std::fs::remove_file(scratch.0.join("reference/inventory.json")).unwrap();
        assert_eq!(
            book.words(),
            [("PRINT".to_string(), "reference/entries/print.md".to_string())]
        );
    }

    #[test]
    fn no_book_says_where_the_help_is_on_the_web() {
        let page = Book::of(None).page(CONTENTS).unwrap();
        assert!(
            page.text.contains("https://github.com/davidshq/QB64Rust"),
            "{}",
            page.text
        );
        assert_eq!(Book::of(None).page("guide/README.md"), None);
    }

    #[test]
    fn a_link_leads_to_a_page_a_heading_an_example_or_the_web() {
        let (scratch, book) = book();
        let from = "guide/tutorial/01-first.md";
        let page = |address: &str, heading: Option<&str>| Target::Page(address.into(), heading.map(str::to_string));
        assert_eq!(
            book.target(from, "../../reference/entries/print.md"),
            page("reference/entries/print.md", None)
        );
        assert_eq!(
            book.target("reference/entries/print.md", "../chapters/file-io.md#opening-a-file"),
            page("reference/chapters/file-io.md", Some("opening-a-file"))
        );
        assert_eq!(book.target(from, "#try-it"), page(from, Some("try-it")));
        assert_eq!(book.target(from, "help:index"), page(INDEX, None));
        assert_eq!(book.target(from, "help:put/2"), Target::Example(Use::Put, 2));
        assert_eq!(
            book.target(from, "../../MANUAL.md#the-settings-file"),
            Target::Web(format!("{WEB}MANUAL.md#the-settings-file"))
        );
        assert_eq!(
            book.target(from, "https://example.org/a.md"),
            Target::Web("https://example.org/a.md".into())
        );
        std::fs::write(scratch.0.join("guide/tutorial/maze.png"), "png").unwrap();
        assert!(book.picture(from, "maze.png").is_some());
        assert_eq!(book.picture(from, "../none.png"), None);
    }

    #[test]
    fn a_link_never_leaves_the_book() {
        assert_eq!(joined("guide", "../../../x.md"), "x.md");
        assert_eq!(joined("guide", "C:/x.md"), "");
        assert_eq!(joined("guide", "a\\..\\..\\x.md"), "x.md");
    }

    #[test]
    fn a_whole_program_can_run_and_a_piece_can_only_be_put_in() {
        let (_scratch, book) = book();
        let hello = book.page("guide/tutorial/01-first.md").unwrap();
        assert_eq!(hello.title, "1. Your first program");
        let whole = Example {
            code: "PRINT \"Hello!\"\nEND\n".into(),
            whole: true,
            next: false,
        };
        assert_eq!(hello.examples, [whole]);
        assert!(hello.text.contains("END\n```\n\n[▶ Run this example](help:run/0)"));
        assert!(!hello.text.contains("<!--"), "{}", hello.text);

        let print = book.page_of_word("https://example.org/docs/reference/print/").unwrap();
        assert!(!print.examples[0].whole);
        assert!(print.text.contains("```\n\n[Put it in my program](help:put/0)"));
        assert!(!print.text.contains("Run this example"));

        // The topic guides are written for the edition `next`; a program in two files cannot run from one.
        let sound = book.page("guide/topics/sound.md").unwrap();
        let kinds: Vec<_> = sound.examples.iter().map(|e| (e.whole, e.next)).collect();
        assert_eq!(kinds, [(true, true), (false, false), (false, false)]);
    }

    #[test]
    fn a_search_finds_words_then_pages_with_the_line() {
        let (_scratch, book) = book();
        let search = |typed: &str| found(typed, &book.words(), &book.searched());
        let page = search("print");
        let (words, pages) = page.text.split_once("## Pages").unwrap();
        assert!(
            words.contains("[PRINT](reference/entries/print.md), [LPRINT]"),
            "{words}"
        );
        assert!(
            pages.trim_start().starts_with("- [PRINT](reference/entries/print.md)"),
            "{pages}"
        );
        assert_eq!(first_link(&page), Some("reference/entries/print.md"));
        // Words that stand apart, and the line shown without its marks.
        let page = search("line open");
        assert!(
            page.text
                .contains(r"[Read a file](guide/cookbook/read.md): Open it\, then read each line\."),
            "{}",
            page.text
        );
        // A title with every word goes before a page that has them somewhere, and a picture's mark is dropped.
        let page_of = |title: &str, text: &str| Searched {
            address: format!("{title}.md"),
            title: title.into(),
            text: format!("# {title}\n{text}"),
            lower: format!("# {title}\n{text}").to_lowercase(),
        };
        let pages = [
            page_of("Mazes", "![A sprite](a.png) may flicker"),
            page_of("Move a sprite without flicker", ""),
        ];
        let page = found("sprite flicker", &[], &pages);
        assert_eq!(first_link(&page), Some("Move a sprite without flicker.md"));
        assert!(page.text.contains(": A sprite may flicker"), "{}", page.text);
        let nothing = search("zzz");
        assert!(nothing.text.contains("Nothing in the help has this."));
        assert_eq!(first_link(&nothing), None);
    }

    #[test]
    fn a_heading_is_found_by_its_name_in_a_link() {
        let text = "# A\n```qb64\n# Try it\n```\n## `CLS` and, Try it!\nx\n";
        let range = heading_at(text, "cls-and-try-it").unwrap();
        assert_eq!(&text[range], "`CLS` and, Try it!");
        assert_eq!(heading_at(text, "try-it"), None);
    }
}
