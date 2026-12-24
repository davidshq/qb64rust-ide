//! Commenting lines out and in again (design D1 and D2 of `typing-aids`). Plain functions over strings: the window puts
//! the result into the editor.
//!
//! A comment that starts with `$` is a command to QB64, such as `'$INCLUDE:'turn.bm'`, with blanks before the `$` too.
//! So such a line is code here and not a comment, and a line that starts with `$` gets two `'`, which end the command.

use std::ops::Range;

/// A text with lines commented out or in, and where its selections are then.
#[derive(Debug, PartialEq, Eq)]
pub struct Toggled {
    /// The whole new text.
    pub text: String,
    /// The selections, in the order given.
    pub selections: Vec<Range<usize>>,
}

/// Whether `text` starts a command: `$` and a letter.
fn is_command(text: &str) -> bool {
    let name = code(text).strip_prefix('$');
    name.is_some_and(|name| name.starts_with(|c: char| c.is_ascii_alphabetic()))
}

/// How many bytes of the comment that `line`, without its indent, starts with are the comment's own: `'` and the blank
/// after it, or the two `'` before a command. `None` when it is no comment.
fn comment_mark(line: &str) -> Option<usize> {
    let rest = line.strip_prefix('\'')?;
    if rest.strip_prefix('\'').is_some_and(|rest| rest.starts_with('$')) {
        return Some(2);
    }
    if is_command(rest) {
        return None;
    }
    Some(if rest.starts_with(' ') { 2 } else { 1 })
}

/// `line` without its indent. Only blanks and tabs are one, each a single byte, so that a column of one line's indent is
/// never inside a character of another's.
fn code(line: &str) -> &str {
    line.trim_start_matches([' ', '\t'])
}

/// The bytes of `line`'s indent.
fn indent(line: &str) -> usize {
    line.len() - code(line).len()
}

/// The ranges of the lines the selections touch, without their line ends, from the first to the last. A selection that
/// ends before the first character of a line does not touch it.
fn lines_of(text: &str, selections: &[Range<usize>]) -> Vec<Range<usize>> {
    let mut lines = Vec::new();
    let mut start = 0;
    for line in text.split('\n') {
        let end = start + line.len();
        let touches = |selection: &Range<usize>| {
            let last = if selection.end > selection.start {
                selection.end - 1
            } else {
                selection.end
            };
            selection.start <= end && last >= start
        };
        if selections.iter().any(touches) {
            lines.push(start..end);
        }
        start = end + 1;
    }
    lines
}

/// Comments out the lines the selections touch, or takes the comment marks away when each of them is a comment. Blank
/// lines are left as they are. `None` when there is nothing to change.
pub fn toggle(text: &str, selections: &[Range<usize>]) -> Option<Toggled> {
    let mut lines = lines_of(text, selections);
    lines.retain(|line| !text[line.clone()].trim().is_empty());
    let marks: Option<Vec<usize>> = lines
        .iter()
        .map(|line| comment_mark(code(&text[line.clone()])))
        .collect();
    let edits: Vec<(Range<usize>, &str)> = match marks {
        Some(marks) => {
            let start = |line: &Range<usize>| line.start + indent(&text[line.clone()]);
            let each = lines.iter().zip(marks);
            each.map(|(line, mark)| (start(line)..start(line) + mark, "")).collect()
        }
        None => {
            // All marks stand in one column, that of the line with the least indent.
            let column = lines.iter().map(|line| indent(&text[line.clone()])).min()?;
            let edit = |line: &Range<usize>| {
                let command = code(&text[line.clone()]).starts_with('$');
                // Blanks between the marks and the `$` would leave two marks that are not the ones taken away again.
                let at = line.start + if command { indent(&text[line.clone()]) } else { column };
                (at..at, if command { "''" } else { "' " })
            };
            lines.iter().map(edit).collect()
        }
    };
    if edits.is_empty() {
        return None;
    }

    let mut new = String::with_capacity(text.len() + 2 * edits.len());
    let mut done = 0;
    for (range, mark) in &edits {
        new.push_str(&text[done..range.start]);
        new.push_str(mark);
        done = range.end;
    }
    new.push_str(&text[done..]);
    // A place at a mark goes after it, but the start of a selection stays before it, so that the mark is selected too.
    let moved = |at: usize, before: bool| {
        let mut place = at;
        for (range, mark) in &edits {
            if range.end < at || (range.end == at && !before) {
                place = place + mark.len() - range.len();
            } else if range.start < at {
                place -= at - range.start;
            }
        }
        place
    };
    let selections = selections
        .iter()
        .map(|s| moved(s.start, !s.is_empty())..moved(s.end, false))
        .collect();
    Some(Toggled { text: new, selections })
}

#[cfg(test)]
mod tests {
    use super::toggle;

    /// Toggles the lines of a text whose selection is from `<` to `>`, or whose cursor is `|`, and marks it again.
    fn toggled(marked: &str) -> String {
        let text = marked.replace(['<', '>', '|'], "");
        let (start, end) = match marked.find('|') {
            Some(at) => (at, at),
            None => (marked.find('<').unwrap(), marked.find('>').unwrap() - 1),
        };
        let new = toggle(&text, std::slice::from_ref(&(start..end))).expect("a change");
        let mut text = new.text;
        let range = new.selections[0].clone();
        if range.is_empty() {
            text.insert(range.start, '|');
        } else {
            text.insert(range.end, '>');
            text.insert(range.start, '<');
        }
        text
    }

    /// Toggling twice gives the text back.
    fn there_and_back(marked: &str, between: &str) {
        assert_eq!(toggled(marked), between);
        assert_eq!(toggled(between), marked);
    }

    #[test]
    fn the_cursors_line_is_commented_and_the_cursor_stays_at_its_character() {
        there_and_back("CLS\nPRINT |1\n", "CLS\n' PRINT |1\n");
        there_and_back("    PRINT |1", "    ' PRINT |1");
    }

    #[test]
    fn the_marks_of_a_selection_stand_in_one_column() {
        there_and_back(
            "<  FOR i = 1 TO 3\n    PRINT i\n\n  NEXT>\nEND",
            "<  ' FOR i = 1 TO 3\n  '   PRINT i\n\n  ' NEXT>\nEND",
        );
    }

    #[test]
    fn a_line_the_selection_only_reaches_is_left() {
        there_and_back("<CLS\n>END", "<' CLS\n>END");
    }

    #[test]
    fn a_selection_with_code_is_commented_whole() {
        there_and_back("<' why\nCLS>", "<' ' why\n' CLS>");
    }

    #[test]
    fn a_comment_without_a_blank_loses_only_its_mark() {
        assert_eq!(toggled("'CLS|"), "CLS|");
    }

    /// `' $INCLUDE` would still include the file.
    #[test]
    fn a_command_is_ended_and_comes_back() {
        there_and_back("$INCLUDE:'a.bi'|", "''$INCLUDE:'a.bi'|");
        there_and_back("'$INCLUDE:'a.bi'|", "' '$INCLUDE:'a.bi'|");
        there_and_back("<  $DYNAMIC\nCLS>", "<  ''$DYNAMIC\n' CLS>");
    }

    #[test]
    fn a_cursor_in_a_mark_taken_away_stays_in_the_line() {
        assert_eq!(toggled("a\n'| CLS"), "a\n|CLS");
    }

    /// Code pasted from a web page can hold no-break spaces, which are two bytes and no indent.
    #[test]
    fn a_no_break_space_is_no_indent() {
        there_and_back("<\u{a0}CLS\n PRINT 1>", "<' \u{a0}CLS\n'  PRINT 1>");
        there_and_back("\u{a0}$DYNAMIC|", "' \u{a0}$DYNAMIC|");
    }

    #[test]
    fn blank_lines_alone_change_nothing() {
        assert_eq!(toggle("a\n  \nb", std::slice::from_ref(&(3..3))), None);
    }

    #[test]
    fn several_cursors_toggle_their_lines() {
        let new = toggle("a\nb\nc", &[4..4, 0..0]).unwrap();
        assert_eq!(new.text, "' a\nb\n' c");
        assert_eq!(new.selections, [8..8, 2..2]);
    }
}
