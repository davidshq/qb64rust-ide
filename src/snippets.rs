//! Snippets: short words that expand into a block of code, with places to fill in (design D5 and D6 of `typing-aids`).
//! The snippets are the language server's. Nothing here knows about the window.

use std::cell::RefCell;
use std::ops::Range;

use serde::Deserialize;

/// A snippet as the server gives it.
#[derive(Debug, Clone, Deserialize)]
pub struct Snippet {
    /// The word it is typed as.
    pub prefix: String,
    /// What it is, for the completion list.
    pub description: String,
    /// Its text, with places such as `${1:name}` and `$0`.
    pub body: String,
}

/// A place to fill in: its number, and every span of the text that holds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stop {
    /// Its number. 0 is where the cursor ends.
    number: u32,
    /// The bytes that hold it. What is typed in one is typed in all.
    pub spans: Vec<Range<usize>>,
}

/// A snippet as it goes into the text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Expanded {
    /// The text.
    pub text: String,
    /// The places in it, in the order they are filled in.
    pub stops: Vec<Stop>,
}

/// Expands a snippet's body for a line indented by `indent`: its tabs are `level`, and each place holds its default.
pub fn expand(body: &str, indent: &str, level: &str) -> Expanded {
    let body = body.replace('\t', level).replace('\n', &format!("\n{indent}"));
    let mut text = String::with_capacity(body.len());
    let mut stops: Vec<Stop> = Vec::new();
    let mut rest = body.as_str();
    while let Some(at) = rest.find('$') {
        text.push_str(&rest[..at]);
        rest = &rest[at + 1..];
        let (inner, after) = match rest.strip_prefix('{').and_then(|inner| inner.split_once('}')) {
            Some(place) => place,
            None => rest.split_at(rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len())),
        };
        let (number, default) = inner.split_once(':').unwrap_or((inner, ""));
        let Ok(number) = number.parse() else {
            // No place: a `$` of the text itself, such as a string's suffix.
            text.push('$');
            continue;
        };
        let span = text.len()..text.len() + default.len();
        text.push_str(default);
        rest = after;
        match stops.iter_mut().find(|stop| stop.number == number) {
            Some(stop) => stop.spans.push(span),
            None => stops.push(Stop {
                number,
                spans: vec![span],
            }),
        }
    }
    text.push_str(rest);
    stops.sort_by_key(|stop| if stop.number == 0 { u32::MAX } else { stop.number });
    Expanded { text, stops }
}

/// A snippet that was put into the text and whose places are being filled in.
#[derive(Debug)]
pub struct Session {
    stops: Vec<Stop>,
    /// The index of the place being filled in.
    at: usize,
    /// The length of the text the spans are of.
    length: usize,
}

impl Session {
    /// The session of a snippet put at the byte `start` of a text that is `length` bytes long now. `None` when it has no
    /// place to fill in.
    pub fn start(expanded: Expanded, start: usize, length: usize) -> Option<Self> {
        let mut stops = expanded.stops;
        for span in stops.iter_mut().flat_map(|stop| &mut stop.spans) {
            *span = span.start + start..span.end + start;
        }
        (!stops.is_empty()).then_some(Self { stops, at: 0, length })
    }

    /// The spans being filled in.
    pub fn spans(&self) -> &[Range<usize>] {
        &self.stops[self.at].spans
    }

    /// Whether the place being filled in is the last.
    pub fn at_end(&self) -> bool {
        self.at + 1 == self.stops.len()
    }

    /// Goes to the next place, or the one before. Says whether there is one.
    pub fn go(&mut self, forward: bool) -> bool {
        let to = if forward { self.at + 1 } else { self.at.wrapping_sub(1) };
        let there = to < self.stops.len();
        if there {
            self.at = to;
        }
        there
    }

    /// Takes in an edit that replaced the bytes `old` with `new` bytes. What is typed in the place being filled in
    /// belongs to it. Says whether the snippet is still whole: an edit across the edge of a place ends it.
    pub fn edited(&mut self, old: &Range<usize>, new: usize) -> bool {
        let moved = |at: usize| at + new - old.len();
        for (ix, stop) in self.stops.iter_mut().enumerate() {
            for span in &mut stop.spans {
                if ix == self.at && span.start <= old.start && old.end <= span.end {
                    span.end = moved(span.end);
                } else if old.end <= span.start {
                    *span = moved(span.start)..moved(span.end);
                } else if old.start < span.end {
                    return false;
                }
            }
        }
        self.length = moved(self.length);
        true
    }

    /// Whether a cursor at the byte `at` of a text `length` bytes long has left the place being filled in. A text of
    /// another length has an edit that was not taken in yet, and nothing is said about it.
    pub fn is_left_by(&self, at: usize, length: usize) -> bool {
        length == self.length && !self.spans().iter().any(|span| (span.start..=span.end).contains(&at))
    }
}

/// A snippet offered in the completion list: where it goes, and what it puts there.
#[derive(Debug, Clone)]
pub struct Offer {
    /// The first byte of the word typed.
    pub start: usize,
    /// What replaces it.
    pub expanded: Expanded,
}

/// The snippets, shared by the window and every editor's completion list.
#[derive(Default)]
pub struct Snippets {
    /// What the server gave; empty before its answer, and with a server that has none.
    pub known: RefCell<Vec<Snippet>>,
    /// Those in the completion list now. The list has no word for the window when one is chosen: the window knows it by
    /// the edit it makes.
    offered: RefCell<Vec<Offer>>,
}

impl Snippets {
    /// The snippets for the word `typed`, which starts at the byte `start` in a line indented by `indent`, each with
    /// what it expands to. They are remembered as offered, in place of those before.
    pub fn offer(&self, typed: &str, start: usize, indent: &str, level: &str) -> Vec<(Snippet, Offer)> {
        let typed = typed.to_lowercase();
        let known = self.known.borrow();
        let found: Vec<(Snippet, Offer)> = known
            .iter()
            .filter(|snippet| !typed.is_empty() && snippet.prefix.to_lowercase().starts_with(&typed))
            .map(|snippet| {
                let expanded = expand(&snippet.body, indent, level);
                (snippet.clone(), Offer { start, expanded })
            })
            .collect();
        *self.offered.borrow_mut() = found.iter().map(|(_, offer)| offer.clone()).collect();
        found
    }

    /// Offers nothing more.
    pub fn withdraw(&self) {
        self.offered.borrow_mut().clear();
    }

    /// The snippet that an edit put `text` at the byte `start` for, if one was offered there.
    pub fn chosen(&self, start: usize, text: &str) -> Option<Expanded> {
        let mut offered = self.offered.borrow_mut();
        let ix = offered
            .iter()
            .position(|offer| offer.start == start && offer.expanded.text == text)?;
        let chosen = offered.swap_remove(ix).expanded;
        offered.clear();
        Some(chosen)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FUNCTION: &str = "FUNCTION ${1:F} (${2})\n\t$0\n\t${1:F} = ${3:0}\nEND FUNCTION";

    /// The texts of the places, in order.
    fn places(expanded: &Expanded) -> Vec<Vec<&str>> {
        let text = |span: &Range<usize>| &expanded.text[span.clone()];
        let stops = expanded.stops.iter();
        stops.map(|stop| stop.spans.iter().map(text).collect()).collect()
    }

    #[test]
    fn a_snippet_expands_with_its_defaults() {
        let expanded = expand(FUNCTION, "", "    ");
        assert_eq!(expanded.text, "FUNCTION F ()\n    \n    F = 0\nEND FUNCTION");
        assert_eq!(places(&expanded), [vec!["F", "F"], vec![""], vec!["0"], vec![""]]);
        assert_eq!(
            expanded.stops[3].spans,
            std::slice::from_ref(&(18..18)),
            "`$0` is the last"
        );
    }

    #[test]
    fn each_line_takes_the_indent() {
        assert_eq!(expand("DO\n\t$0\nLOOP", "  ", "  ").text, "DO\n    \n  LOOP");
    }

    #[test]
    fn a_dollar_that_is_no_place_stays() {
        let expanded = expand("PRINT a$; ${1:b$}", "", "");
        assert_eq!(expanded.text, "PRINT a$; b$");
        assert_eq!(places(&expanded), [["b$"]]);
    }

    /// Types `Sum` over the name, whose two spans are replaced from the last to the first, as the editor does.
    #[test]
    fn what_is_typed_moves_the_other_places() {
        let mut session = Session::start(expand(FUNCTION, "", "    "), 10, 100).unwrap();
        assert_eq!(session.spans(), [19..20, 33..34]);
        assert!(session.edited(&(33..34), 3));
        assert!(session.edited(&(19..20), 3));
        assert_eq!(session.spans(), [19..22, 35..38]);
        assert!(session.go(true));
        assert_eq!(session.spans(), std::slice::from_ref(&(24..24)));
        assert!(!session.is_left_by(24, 104));
        assert!(session.is_left_by(25, 104));
        assert!(!session.is_left_by(25, 105), "an edit is still to come");
        assert!(session.go(true) && session.go(true));
        assert!(session.at_end());
        assert!(!session.go(true));
        assert_eq!(session.spans(), std::slice::from_ref(&(30..30)));
    }

    #[test]
    fn an_edit_across_a_place_ends_the_session() {
        let mut session = Session::start(expand(FUNCTION, "", "    "), 0, 49).unwrap();
        assert!(!session.edited(&(0..49), 0), "an Undo takes the whole snippet away");
    }

    #[test]
    fn an_offer_is_known_by_its_edit() {
        let snippets = Snippets::default();
        snippets.known.borrow_mut().push(Snippet {
            prefix: "do".into(),
            description: String::new(),
            body: "DO\n\t$0\nLOOP".into(),
        });
        assert!(snippets.offer("x", 0, "", "  ").is_empty());
        assert_eq!(snippets.offer("D", 4, "", "  ").len(), 1);
        assert_eq!(snippets.chosen(3, "DO\n  \nLOOP"), None);
        assert!(snippets.chosen(4, "DO\n  \nLOOP").is_some());
        assert_eq!(snippets.chosen(4, "DO\n  \nLOOP"), None, "once");
    }
}
