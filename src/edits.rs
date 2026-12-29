//! The language server's edits, applied to a text (design D4 and D5 of `code-tools`). Plain functions over strings:
//! the window puts the result into the editor.

use std::ops::Range;

use lsp_types::{Position, TextEdit};

/// The byte in `text` that a position of the server names. Its column counts UTF-16 units; one past the end of the
/// line is the line's end, and a line past the last is the end of the text.
pub fn offset_of(text: &str, position: Position) -> usize {
    let mut start = 0;
    for _ in 0..position.line {
        match text[start..].find('\n') {
            Some(end) => start += end + 1,
            None => return text.len(),
        }
    }
    let line = text[start..].split('\n').next().unwrap_or("");
    let mut units = position.character as usize;
    for (at, c) in line.char_indices() {
        if units < c.len_utf16() {
            return start + at;
        }
        units -= c.len_utf16();
    }
    start + line.len()
}

/// The position, as the server counts, of a byte in `text`.
pub fn position_of(text: &str, offset: usize) -> Position {
    let before = &text[..offset];
    let start = before.rfind('\n').map_or(0, |end| end + 1);
    let count = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
    Position::new(
        count(before.matches('\n').count()),
        count(before[start..].encode_utf16().count()),
    )
}

/// The column in characters, as the editor counts, of a position of the server.
pub fn character_column(text: &str, position: Position) -> u32 {
    let before = &text[..offset_of(text, position)];
    let start = before.rfind('\n').map_or(0, |end| end + 1);
    u32::try_from(before[start..].chars().count()).unwrap_or(u32::MAX)
}

/// A text with edits applied.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Applied {
    /// The whole new text.
    pub text: String,
    /// Where the cursor belongs in it.
    pub cursor: usize,
}

/// Applies `edits`, which all name places in `text`, with the cursor at the byte `cursor`. `None` when two of them
/// overlap, which no server may send.
pub fn apply(text: &str, edits: &[TextEdit], cursor: usize) -> Option<Applied> {
    let edits = edits
        .iter()
        .map(|edit| {
            let range = offset_of(text, edit.range.start)..offset_of(text, edit.range.end);
            // The editor's lines end in `\n` alone; the file's own ending comes back when it is saved.
            (range, edit.new_text.replace("\r\n", "\n"))
        })
        .collect();
    apply_bytes(text, edits, cursor)
}

/// [`apply`] for edits that name bytes of `text`.
pub fn apply_bytes(text: &str, mut edits: Vec<(Range<usize>, String)>, cursor: usize) -> Option<Applied> {
    // Stable, so that two insertions at one place keep their order.
    edits.sort_by_key(|(range, _)| (range.start, range.end));
    let mut new = String::with_capacity(text.len());
    let mut done = 0;
    let mut moved = None;
    for (range, inserted) in &edits {
        if range.start < done || range.end < range.start {
            return None;
        }
        if moved.is_none() && cursor < range.start {
            moved = Some(new.len() + cursor - done);
        }
        new.push_str(&text[done..range.start]);
        if moved.is_none() && cursor < range.end {
            moved = Some(new.len() + inside(&text[range.clone()], inserted, cursor - range.start));
        }
        new.push_str(inserted);
        done = range.end;
    }
    let cursor = moved.unwrap_or_else(|| new.len() + cursor - done);
    new.push_str(&text[done..]);
    Some(Applied { text: new, cursor })
}

/// Where a cursor at `at` in a replaced part `old` belongs in `new`: in the same line, as far from the line's first
/// word as before.
fn inside(old: &str, new: &str, at: usize) -> usize {
    let before = &old[..at];
    let line = before.matches('\n').count();
    let start = before.rfind('\n').map_or(0, |end| end + 1);
    let indent = |line: &str| line.len() - line.trim_start_matches([' ', '\t']).len();
    let old_line = old[start..].split('\n').next().unwrap_or("");
    let column = at - start;

    let Some(new_line) = new.split('\n').nth(line) else {
        return new.len();
    };
    let new_start: usize = new.split('\n').take(line).map(|line| line.len() + 1).sum();
    let column = if column < indent(old_line) {
        column.min(indent(new_line))
    } else {
        column - indent(old_line) + indent(new_line)
    };
    let mut column = column.min(new_line.len());
    while !new_line.is_char_boundary(column) {
        column -= 1;
    }
    new_start + column
}

/// The part of `old` to replace, and what with, to make it `new`; `None` when they are equal.
pub fn difference<'a>(old: &str, new: &'a str) -> Option<(Range<usize>, &'a str)> {
    if old == new {
        return None;
    }
    let mut start = old.bytes().zip(new.bytes()).take_while(|(a, b)| a == b).count();
    while !old.is_char_boundary(start) || !new.is_char_boundary(start) {
        start -= 1;
    }
    let (old_rest, new_rest) = (&old[start..], &new[start..]);
    let mut same = old_rest
        .bytes()
        .rev()
        .zip(new_rest.bytes().rev())
        .take_while(|(a, b)| a == b)
        .count();
    while !old_rest.is_char_boundary(old_rest.len() - same) || !new_rest.is_char_boundary(new_rest.len() - same) {
        same -= 1;
    }
    Some((start..old.len() - same, &new[start..new.len() - same]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use lsp_types::Range as Lines;

    /// An edit from one line and column to another, both from 0.
    fn edit(from: (u32, u32), to: (u32, u32), new: &str) -> TextEdit {
        TextEdit::new(
            Lines::new(Position::new(from.0, from.1), Position::new(to.0, to.1)),
            new.into(),
        )
    }

    /// `text` with its `|` taken out, and where that was.
    fn at(text: &str) -> (String, usize) {
        (text.replacen('|', "", 1), text.find('|').expect("a cursor"))
    }

    /// Applies edits to a text whose cursor is `|`, and shows the cursor in the result.
    fn applied(text: &str, edits: &[TextEdit]) -> String {
        let (text, cursor) = at(text);
        let mut new = apply(&text, edits, cursor).expect("no overlap");
        new.text.insert(new.cursor, '|');
        new.text
    }

    #[test]
    fn a_column_counts_utf_16_units() {
        let text = "a\nPRINT \"🎉é\"; x\n";
        let x = text.find('x').unwrap();
        assert_eq!(position_of(text, x), Position::new(1, 13));
        assert_eq!(offset_of(text, Position::new(1, 13)), x);
        assert_eq!(character_column(text, Position::new(1, 13)), 12);
        assert_eq!(offset_of(text, Position::new(0, 9)), 1, "past the end of a line");
        assert_eq!(offset_of(text, Position::new(9, 0)), text.len(), "past the last line");
        assert_eq!(position_of(text, text.len()), Position::new(2, 0));
    }

    #[test]
    fn edits_by_bytes_are_all_made() {
        let new = |range| (range, "é".to_string());
        let applied = apply_bytes("é = 1: é", vec![new(0..2), new(8..10)], 10).unwrap();
        assert_eq!((applied.text.as_str(), applied.cursor), ("é = 1: é", 10));
        assert!(
            apply_bytes("abc", vec![new(0..2), new(1..3)], 0).is_none(),
            "they overlap"
        );
    }

    #[test]
    fn several_edits_in_one_line_are_all_made() {
        let edits = [edit((0, 8), (0, 9), "count"), edit((0, 0), (0, 1), "count")];
        assert_eq!(applied("n = 1 + n|", &edits), "count = 1 + count|");
        assert_eq!(applied("n = |1 + n", &edits), "count = |1 + count");
        assert_eq!(applied("|n = 1 + n", &edits), "|count = 1 + count");
    }

    #[test]
    fn edits_that_shorten_the_text_below_the_cursor_leave_it() {
        assert_eq!(applied("|n = total\n", &[edit((0, 4), (0, 9), "t")]), "|n = t\n");
    }

    #[test]
    fn edits_that_overlap_are_refused() {
        assert_eq!(
            apply("abcdef", &[edit((0, 0), (0, 3), "x"), edit((0, 2), (0, 4), "y")], 0),
            None
        );
    }

    #[test]
    fn the_cursor_keeps_its_place_in_a_line_that_is_laid_out() {
        let whole = edit((0, 0), (3, 0), "Sub a\n    Print who$\nEnd Sub\n");
        assert_eq!(
            applied("SUB a\nprint |who$\nEND SUB\n", std::slice::from_ref(&whole)),
            "Sub a\n    Print |who$\nEnd Sub\n"
        );
        assert_eq!(
            applied("SUB a\nprint who$\nEND SUB\n|", std::slice::from_ref(&whole)),
            "Sub a\n    Print who$\nEnd Sub\n|"
        );
    }

    #[test]
    fn a_line_added_above_moves_the_cursor_down() {
        assert_eq!(
            applied("|ENUM Hue\n", &[edit((0, 0), (0, 0), "$EXTENSIONS:ENUM\r\n")]),
            "$EXTENSIONS:ENUM\n|ENUM Hue\n"
        );
    }

    #[test]
    fn only_what_differs_is_replaced() {
        assert_eq!(difference("a b c", "a b c"), None);
        assert_eq!(difference("a bb c", "a x c"), Some((2..4, "x")));
        assert_eq!(difference("aa", "aaa"), Some((2..2, "a")));
        // `é` and `è` share their first byte.
        assert_eq!(difference("é", "è"), Some((0..2, "è")));
        // `é` and `ũ` share their last byte.
        assert_eq!(difference("é", "ũ"), Some((0..2, "ũ")));
    }
}
