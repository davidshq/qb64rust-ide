//! Growing the selection to what is around it, and shrinking it back (the OpenSpec change `look-and-settings`). What is
//! around a place, such as an expression, a statement or a block, comes from the language server.

use std::ops::Range;

use gpui_kit::*;
use lsp_types::SelectionRange;
use serde_json::json;

use super::{Ide, Status};
use crate::edits;
use crate::menus::{ExpandSelection, ShrinkSelection};
use crate::providers::answer;

/// The first range around `selected` that is larger, of those from the server, which go from the inside out.
fn next_around(text: &str, selected: &Range<usize>, around: Option<SelectionRange>) -> Option<Range<usize>> {
    let mut next = around;
    while let Some(SelectionRange { range, parent }) = next {
        let found = edits::offset_of(text, range.start)..edits::offset_of(text, range.end);
        if found.start <= selected.start && selected.end <= found.end && found != *selected {
            return Some(found);
        }
        next = parent.map(|parent| *parent);
    }
    None
}

impl Ide {
    /// Whether a panel has the keys. The two keys then belong to its own text.
    fn panel_has_keys(&self, window: &Window, cx: &App) -> bool {
        [&self.left_focus, &self.right_focus, &self.bottom_focus]
            .iter()
            .any(|panel| panel.contains_focused(window, cx))
    }

    /// Shift+Alt+Right: selects what is around the selection.
    pub(super) fn expand_selection(&mut self, _: &ExpandSelection, window: &mut Window, cx: &mut Context<Self>) {
        if self.panel_has_keys(window, cx) {
            cx.propagate();
            return;
        }
        let Some(document) = self.asked_document(cx) else {
            return;
        };
        let id = self.tab().id;
        let text = self.tab().editor.read(cx).value();
        let selected = self.tab().editor.read(cx).selected_range();
        let position = edits::position_of(&text, selected.start);
        let asked = document.ask_about("textDocument/selectionRange", &text, json!({ "positions": [position] }));
        cx.spawn_in(window, async move |this, cx| {
            let found = answer::<Option<Vec<SelectionRange>>>(asked).await;
            let _ = this.update_in(cx, |this, _, cx| {
                let around = match found {
                    Ok(found) => found.and_then(|found| found.into_iter().next()),
                    Err(error) => {
                        this.say(Status::Problem(format!("The selection stays as it is: {error}")), cx);
                        return;
                    }
                };
                let Some(ix) = this.index_of(id) else { return };
                let editor = this.tabs[ix].editor.clone();
                let state = editor.read(cx);
                // The answer is about the text and the selection that were asked about.
                if state.value() != text || state.selected_range() != selected {
                    return;
                }
                if let Some(next) = next_around(&text, &selected, around) {
                    let grown = &mut this.tabs[ix].grown;
                    // A selection made by hand starts anew.
                    if grown.last().is_none_or(|(_, to)| *to != selected) {
                        grown.clear();
                    }
                    grown.push((selected, next.clone()));
                    editor.update(cx, |state, cx| state.set_selected_range(next, cx));
                }
            });
        })
        .detach();
    }

    /// Shift+Alt+Left: takes the last growth back.
    pub(super) fn shrink_selection(&mut self, _: &ShrinkSelection, window: &mut Window, cx: &mut Context<Self>) {
        if self.panel_has_keys(window, cx) {
            cx.propagate();
            return;
        }
        let front = self.front;
        let tab = &mut self.tabs[front];
        let selected = tab.editor.read(cx).selected_range();
        match tab.grown.pop() {
            Some((from, to)) if to == selected => {
                tab.editor.update(cx, |state, cx| state.set_selected_range(from, cx));
            }
            _ => tab.grown.clear(),
        }
    }
}
