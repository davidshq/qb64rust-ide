//! Help while typing (OpenSpec change `typing-aids`): commenting lines out and in, the closing line of a block, snippets,
//! and tidying each line as the cursor leaves it. What a block's closing line is, the snippets and how a line is laid out
//! come from the language server.

use std::ops::Range;
use std::path::Path;

use gpui_kit::component::input::{InputEdit, InputEditsEvent};
use gpui_kit::*;
use lsp_types::{Position, TextEdit};
use serde_json::{Value, json};

use super::Ide;
use crate::comment;
use crate::edits::{self, Applied};
use crate::history::SETTINGS_FILE;
use crate::menus::{NextPlace, PreviousPlace, ToggleComment};
use crate::providers::answer;
use crate::snippets::{Session, Snippet};

/// How the editor indents, as the server is told it.
fn layout_options() -> Value {
    json!({ "tabSize": 4, "insertSpaces": true })
}

/// Whether `settings.json` in the IDE's data folder turns on tidying each line, and what is wrong with that setting. A
/// file that cannot be read is the history's to report, which reads it too.
pub fn tidies_lines(data: &Path) -> (bool, Option<String>) {
    let text = std::fs::read_to_string(data.join(SETTINGS_FILE)).unwrap_or_default();
    let settings: Value = serde_json::from_str(&text).unwrap_or_default();
    match &settings["typing"]["tidy_lines"] {
        Value::Null => (false, None),
        Value::Bool(on) => (*on, None),
        other => {
            let why = format!("{SETTINGS_FILE}: `tidy_lines` must be true or false, not {other}; its default is used");
            (false, Some(why))
        }
    }
}

/// Where the line `line` is after an edit; `None` when the edit joined it to the line before.
fn line_after(line: u32, edit: &InputEdit) -> Option<u32> {
    let row = |row: usize| u32::try_from(row).unwrap_or(u32::MAX);
    let (start, old_end) = (row(edit.start_position.row), row(edit.old_end_position.row));
    let new_end = row(edit.new_end_position.row);
    // Whole lines put before the line push it down.
    let pushed = line == start && start == old_end && edit.start_position.column == 0;
    if line > old_end || (pushed && new_end > start && edit.new_end_position.column == 0) {
        Some(line - old_end + new_end)
    } else {
        (line <= start).then_some(line)
    }
}

impl Ide {
    /// Takes in the edits of a change, whoever made it: the noted lines and the places of a snippet move with the text,
    /// and an edit that puts in an offered snippet starts its filling in.
    pub(super) fn edits_made(&mut self, id: u64, event: &InputEditsEvent, cx: &mut Context<Self>) {
        let Some(ix) = self.index_of(id) else { return };
        for (edit, _) in event.edits() {
            let tab = &mut self.tabs[ix];
            tab.typed_line = tab.typed_line.and_then(|line| line_after(line, edit));
            tab.untidy = tab.untidy.iter().filter_map(|line| line_after(*line, edit)).collect();
            let old = edit.start_byte..edit.old_end_byte;
            let new = edit.new_end_byte - edit.start_byte;
            if let Some((_, session)) = self.filling.as_mut().filter(|(of, _)| *of == id)
                && !session.edited(&old, new)
            {
                self.stop_filling(cx);
            }
        }
        if let [(edit, after)] = event.edits() {
            let put = after.slice(edit.start_byte..edit.new_end_byte).to_string();
            if let Some(expanded) = self.snippets.chosen(edit.start_byte, &put) {
                self.filling = Session::start(expanded, edit.start_byte, after.len()).map(|session| (id, session));
                self.select_place(cx);
            }
        }
    }

    // Comments.

    /// Ctrl+/: comments out the selected lines, or takes their comment marks away.
    pub(super) fn toggle_comment(&mut self, _: &ToggleComment, window: &mut Window, cx: &mut Context<Self>) {
        let id = self.tab().id;
        self.text_changed(id, window, cx);
        let selections = self.tab().editor.read(cx).selections();
        let ranges: Vec<Range<usize>> = selections.iter().map(|(range, _)| range.clone()).collect();
        let Some(new) = comment::toggle(&self.tab().seen, &ranges) else {
            return;
        };
        self.close_hint(cx);
        let cursor = new.selections[0].end;
        self.put_text(id, &Applied { text: new.text, cursor }, window, cx);
        let selections = new.selections.into_iter().zip(selections);
        let selections = selections.map(|(range, (_, reversed))| (range, reversed)).collect();
        let editor = self.tab().editor.clone();
        editor.update(cx, |state, cx| state.set_selections(selections, cx));
    }

    // The closing line of a block.

    /// After Enter: asks the server for the closing line of the block that the line above has just opened. A server that
    /// does not know the question gives an error, and nothing is added.
    pub(super) fn enter_pressed(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ix) = self.index_of(id) else { return };
        let state = self.tabs[ix].editor.read(cx);
        if state.selections().len() > 1 {
            return;
        }
        let (text, cursor) = (state.text().to_string(), state.cursor());
        let Some(document) = &self.tabs[ix].document else {
            return;
        };
        let more = json!({ "ch": "\n", "options": layout_options() });
        let asked = document.ask_at("textDocument/onTypeFormatting", &text, cursor, more);
        self.closing += 1;
        cx.spawn_in(window, async move |this, cx| {
            let edits = answer::<Option<Vec<TextEdit>>>(asked).await.ok().flatten();
            let _ = this.update_in(cx, |this, window, cx| {
                this.closing -= 1;
                if let Some(edits) = edits.filter(|edits| !edits.is_empty()) {
                    this.close_block(id, &text, cursor, &edits, window, cx);
                }
                this.tidy(id, window, cx);
            });
        })
        .detach();
    }

    /// Adds the closing line as one step of Undo. The server was asked about `asked`, with the cursor at the byte `at`;
    /// what was typed since then stays, as long as it is in the cursor's line.
    fn close_block(
        &mut self,
        id: u64,
        asked: &str,
        at: usize,
        edits: &[TextEdit],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.text_changed(id, window, cx);
        let Some(ix) = self.index_of(id) else { return };
        let now = self.tabs[ix].seen.clone();
        let cursor = self.tabs[ix].editor.read(cx).cursor();
        if now == asked && cursor == at {
            let Some(mut new) = edits::apply(asked, edits, at) else {
                return;
            };
            let line = edits::position_of(asked, at).line;
            new.cursor = edits::offset_of(&new.text, Position::new(line, u32::MAX));
            self.put_text(id, &new, window, cx);
            self.note_closing_line(id, line + 1, window, cx);
            return;
        }
        // The closing line is the last edit; the one before it only indents the line that was typed in meanwhile.
        let Some(closing) = edits.last() else { return };
        let place = edits::offset_of(asked, closing.range.start);
        let above = &asked[..asked[..at].rfind('\n').map_or(0, |end| end + 1)];
        let below = &asked[place..];
        if now.len() < above.len() + below.len() || !now.starts_with(above) || !now.ends_with(below) {
            return;
        }
        let line_ended = asked[above.len()..place].ends_with('\n');
        let place = now.len() - below.len();
        let typed = &now[above.len()..place];
        let typed = if line_ended {
            typed.strip_suffix('\n')
        } else {
            Some(typed)
        };
        // Undo has taken the Enter back, or the user has ended the line too and may have closed the block.
        if typed.is_none_or(|typed| typed.contains('\n')) {
            return;
        }
        let added = closing.new_text.replace("\r\n", "\n");
        let text = format!("{}{added}{below}", &now[..place]);
        // At the place itself the cursor has moved down to the next line, unless the text ends there.
        let pushed_down = cursor > place || (cursor == place && line_ended);
        let cursor = if pushed_down { cursor + added.len() } else { cursor };
        let line = edits::position_of(&text, place + usize::from(added.starts_with('\n'))).line;
        self.put_text(id, &Applied { text, cursor }, window, cx);
        self.note_closing_line(id, line, window, cx);
    }

    /// Notes the added line `line` as one to tidy, like those the user typed. It waits for the edit that added it to be
    /// taken in, which would move the line.
    fn note_closing_line(&mut self, id: u64, line: u32, window: &mut Window, cx: &mut Context<Self>) {
        if !self.tidies {
            return;
        }
        cx.defer_in(window, move |this, _, _| {
            if let Some(ix) = this.index_of(id) {
                this.tabs[ix].untidy.push(line);
            }
        });
    }

    // Snippets.

    /// Asks the server for its snippets. One that has none gives an error, and none are offered.
    pub(super) fn ask_snippets(&mut self, cx: &mut Context<Self>) {
        let Some(client) = &self.client else { return };
        let asked = client.request("qb64rust/snippets", json!({}));
        let snippets = self.snippets.clone();
        cx.spawn(async move |_, _| {
            if let Ok(Some(found)) = answer::<Option<Vec<Snippet>>>(asked).await {
                *snippets.known.borrow_mut() = found;
            }
        })
        .detach();
    }

    /// Whether the places of a snippet in the file in front are being filled in.
    pub(super) fn is_filling(&self) -> bool {
        self.filling.as_ref().is_some_and(|(id, _)| *id == self.tab().id)
    }

    /// Selects the place being filled in, so that typing replaces it. The last one ends the filling in.
    fn select_place(&mut self, cx: &mut Context<Self>) {
        let Some((id, session)) = &self.filling else { return };
        let Some(ix) = self.index_of(*id) else { return };
        let spans = session.spans().iter().map(|span| (span.clone(), false)).collect();
        let last = session.at_end();
        let editor = self.tabs[ix].editor.clone();
        editor.update(cx, |state, cx| state.set_selections(spans, cx));
        if last {
            self.stop_filling(cx);
        }
        cx.notify();
    }

    /// Ends the filling in; the text stays.
    pub(super) fn stop_filling(&mut self, cx: &mut Context<Self>) {
        if self.filling.take().is_some() {
            cx.notify();
        }
    }

    /// Goes to the next place of the snippet, or the one before. Outside the code the key is not the snippet's.
    fn go_to_place_of_snippet(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        let in_code = self.tab().editor.focus_handle(cx).is_focused(window);
        match &mut self.filling {
            Some((_, session)) if in_code => {
                if session.go(forward) {
                    self.select_place(cx);
                }
            }
            _ => cx.propagate(),
        }
    }

    /// Tab while a snippet is filled in.
    pub(super) fn next_place(&mut self, _: &NextPlace, window: &mut Window, cx: &mut Context<Self>) {
        self.go_to_place_of_snippet(true, window, cx);
    }

    /// Shift+Tab while a snippet is filled in.
    pub(super) fn previous_place(&mut self, _: &PreviousPlace, window: &mut Window, cx: &mut Context<Self>) {
        self.go_to_place_of_snippet(false, window, cx);
    }

    // Tidying.

    /// Notes the line the user has just typed in. The change was made to the text `before`. What Undo and Redo change is
    /// not noted: tidying it would take away what they gave back, and Redo with it.
    pub(super) fn typed(&mut self, id: u64, before: &SharedString, cx: &mut Context<Self>) {
        let undone = self.undoing.take().is_some_and(|text| text == *before);
        let Some(ix) = self.index_of(id).filter(|_| self.tidies) else {
            return;
        };
        let tab = &mut self.tabs[ix];
        if undone {
            tab.typed_line = None;
            tab.untidy.clear();
            return;
        }
        let line = tab.editor.read(cx).cursor_position().line;
        if let Some(left) = tab.typed_line.replace(line).filter(|left| *left != line) {
            tab.untidy.push(left);
        }
    }

    /// Undo or Redo is about to change the text.
    pub(super) fn before_undo(&mut self, cx: &mut Context<Self>) {
        self.undoing = Some(self.tab().editor.read(cx).value());
    }

    /// The cursor may have moved: out of the line typed in, or out of the place of a snippet.
    pub(super) fn cursor_moved(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ix) = self.index_of(id) else { return };
        let state = self.tabs[ix].editor.read(cx);
        let (cursor, length) = (state.cursor(), state.text().len());
        let line = state.cursor_position().line;
        if let Some((of, session)) = &self.filling
            && *of == id
            && session.is_left_by(cursor, length)
        {
            self.stop_filling(cx);
        }
        if !self.tidies {
            return;
        }
        let tab = &mut self.tabs[ix];
        // With a change still to be taken in, the lines are not where they were noted.
        if length == tab.seen.len()
            && let Some(left) = tab.typed_line.take_if(|typed| *typed != line)
        {
            tab.untidy.push(left);
        }
        self.tidy(id, window, cx);
    }

    /// Lays out the lines of a tab that were typed in and left, all but the cursor's. The server can only do so when the
    /// program has no syntax error, so until then they wait, and each parse without an error asks again. So does one
    /// after a text that was changed before the answer came. The errors known can be those of an older text: the server
    /// then refuses, and the lines wait for the next parse.
    pub(super) fn tidy(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) {
        if self.tidying.is_some() || self.tidy_refused || self.closing > 0 || self.filling.is_some() {
            return;
        }
        let Some(ix) = self.index_of(id) else { return };
        let tab = &self.tabs[ix];
        let state = tab.editor.read(cx);
        let cursor = state.cursor_position().line;
        let lines: Vec<u32> = tab.untidy.iter().copied().filter(|line| *line != cursor).collect();
        let (Some(first), Some(last)) = (lines.iter().min(), lines.iter().max()) else {
            return;
        };
        let clean = tab.errors.as_ref().is_some_and(Vec::is_empty);
        let selecting = state.selections().iter().any(|(range, _)| !range.is_empty()) || state.selections().len() > 1;
        if !clean || selecting || state.text().len() != tab.seen.len() {
            return;
        }
        let Some(document) = tab.document.clone() else { return };
        let (before, path) = (tab.seen.clone(), tab.path.clone());
        let end = edits::position_of(&before, edits::offset_of(&before, Position::new(*last, u32::MAX)));
        let more = json!({
            "range": { "start": Position::new(*first, 0), "end": end },
            "options": layout_options(),
        });
        let asked = document.ask_about("textDocument/rangeFormatting", &before, more);
        self.tidying = Some(cx.spawn_in(window, async move |this, cx| {
            let edits = answer::<Option<Vec<TextEdit>>>(asked).await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.tidying = None;
                this.text_changed(id, window, cx);
                let (Some(ix), Ok(edits)) = (this.index_of(id), edits) else {
                    return;
                };
                let tab = &mut this.tabs[ix];
                let line = tab.editor.read(cx).cursor_position().line;
                if this.tidy_refused || tab.seen != before || lines.contains(&line) {
                    return;
                }
                tab.untidy.retain(|line| !lines.contains(line));
                // The lines between them are not the user's typing, and stay as they are.
                let mut edits = edits.unwrap_or_default();
                edits.retain(|edit| lines.contains(&edit.range.start.line));
                if !edits.is_empty() {
                    let _ = this.make_changes(&vec![(path, edits)], &vec![(id, before)], window, cx);
                }
            });
        }));
    }
}

#[cfg(test)]
mod tests {
    // Named, not `super::*`: that would bring in gpui's own `test` macro in place of Rust's.
    use super::line_after;
    use gpui_kit::component::input::{InputEdit, Point};

    /// An edit from a row and column to another, whose new text ends at a third.
    fn edit(start: (usize, usize), old_end: (usize, usize), new_end: (usize, usize)) -> InputEdit {
        let point = |(row, column)| Point::new(row, column);
        InputEdit {
            start_byte: 0,
            old_end_byte: 0,
            new_end_byte: 0,
            start_position: point(start),
            old_end_position: point(old_end),
            new_end_position: point(new_end),
        }
    }

    #[test]
    fn a_line_moves_with_the_lines_above_it() {
        let enter = edit((3, 5), (3, 5), (4, 0));
        assert_eq!(line_after(2, &enter), Some(2));
        assert_eq!(line_after(3, &enter), Some(3), "the line that was cut");
        assert_eq!(line_after(4, &enter), Some(5));
        let line_above = edit((3, 0), (3, 0), (4, 0));
        assert_eq!(line_after(3, &line_above), Some(4));
        let joined = edit((2, 7), (3, 0), (2, 7));
        assert_eq!(line_after(3, &joined), None);
        assert_eq!(line_after(4, &joined), Some(3));
    }
}
