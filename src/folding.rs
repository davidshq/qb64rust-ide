//! The blocks that can be folded, which the language server names.
//!
//! The editor takes them from its highlighter, and paints the server's colors and errors only for a text that has one.
//! So BASIC has a highlighter of its own, which draws nothing and asks the server for the blocks.

use std::cell::RefCell;
use std::ops::Range;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::component::input::{
    EditorState, FoldRange, HighlightStyleResolver, InputEdit, InputHighlighter, InputHighlighterFactory, Rope,
};
use gpui_kit::{Context, HighlightStyle, SharedString, Task, Window};
use lsp_types::FoldingRange;
use serde_json::json;

use crate::highlight::LANGUAGE;
use crate::providers::{Document, answer};

/// How long the user must stop typing before the server is asked again.
const TYPING_PAUSE: Duration = Duration::from_millis(100);

/// The highlighter of a tab's editor. Without a server nothing folds.
pub fn highlighter(document: Option<Rc<Document>>) -> InputHighlighterFactory {
    Rc::new(move |_| {
        Some(Box::new(Folds {
            document: document.clone(),
            blocks: Rc::default(),
            asking: None,
        }))
    })
}

/// The blocks of one text.
struct Folds {
    document: Option<Rc<Document>>,
    /// The server's last answer, moved along with the edits since.
    blocks: Rc<RefCell<Vec<FoldRange>>>,
    /// The question that waits. A new one takes its place.
    asking: Option<Task<()>>,
}

impl InputHighlighter for Folds {
    fn language(&self) -> SharedString {
        LANGUAGE.into()
    }

    fn update(
        &mut self,
        edit: Option<InputEdit>,
        _text: &Rope,
        folding: bool,
        _window: &mut Window,
        cx: &mut Context<EditorState>,
    ) {
        if let Some(edit) = edit {
            self.blocks.borrow_mut().retain_mut(|block| moved(block, &edit));
        }
        let Some(document) = self.document.clone().filter(|_| folding) else {
            return;
        };
        let pause = if self.asking.is_none() {
            Duration::ZERO
        } else {
            TYPING_PAUSE
        };
        let blocks = self.blocks.clone();
        self.asking = Some(cx.spawn(async move |editor, cx| {
            if !pause.is_zero() {
                cx.background_executor().timer(pause).await;
            }
            let Ok(text) = editor.read_with(cx, |editor, _| editor.value()) else {
                return;
            };
            // The server answers about blocks from its last parse, which may be of an older text. A question about
            // selections waits for the parse of the newest one, so an empty one goes first.
            let parsed = document.ask_about("textDocument/selectionRange", &text, json!({ "positions": [] }));
            let _ = parsed.recv().await;
            let asked = document.ask_about("textDocument/foldingRange", &text, json!({}));
            // A failed answer leaves the blocks.
            let Ok(found) = answer::<Option<Vec<FoldingRange>>>(asked).await else {
                return;
            };
            let found: Vec<_> = found.unwrap_or_default().iter().map(block_of).collect();
            blocks.borrow_mut().clone_from(&found);
            let _ = editor.update(cx, |editor, cx| editor.apply_highlighter_fold_candidates(found, cx));
        }));
    }

    fn styles(&self, range: &Range<usize>, _: &dyn HighlightStyleResolver) -> Vec<(Range<usize>, HighlightStyle)> {
        vec![(range.clone(), HighlightStyle::default())]
    }

    fn fold_ranges(&self, _text: &Rope) -> Vec<FoldRange> {
        self.blocks.borrow().clone()
    }
}

/// A block of the server's as the editor's: the server names the last line that is hidden, the editor the line after it.
fn block_of(range: &FoldingRange) -> FoldRange {
    FoldRange::new(range.start_line as usize, range.end_line as usize + 1)
}

/// Moves a block with an edit, so that its icon stays while the user types. The answer is whether it is still there.
fn moved(block: &mut FoldRange, edit: &InputEdit) -> bool {
    let (first, last, new_last) = (
        edit.start_position.row,
        edit.old_end_position.row,
        edit.new_end_position.row,
    );
    let row = |row: usize| {
        if row > last || (row == last && edit.old_end_position.column == 0) {
            Some(row - last + new_last)
        } else {
            (row <= first).then_some(row)
        }
    };
    let (Some(start), Some(end)) = (row(block.start_line), row(block.end_line)) else {
        return false;
    };
    *block = FoldRange::new(start, end);
    end > start + 1
}

#[cfg(test)]
mod tests {
    use gpui_kit::TestAppContext;
    use serde_json::{Value, json};

    use super::{FoldRange, TYPING_PAUSE};
    use crate::lsp_client::StandIn;
    use crate::window_tests::Fixture;

    /// A SUB with a loop in it.
    const PROGRAM: &str = "Show\nSUB Show\n  FOR i = 1 TO 3\n    PRINT i\n  NEXT\n  BEEP\nEND SUB\n";

    /// The first and the last line, from 1, of each block that can be folded in the file in front.
    fn blocks(fixture: &Fixture, cx: &mut TestAppContext) -> Vec<(usize, usize)> {
        let lines = |block: &FoldRange| (block.start_line + 1, block.end_line);
        fixture.with(cx, |_, cx| {
            let editor = fixture.ide.read(cx).editor().read(cx);
            editor.fold_candidates().iter().map(lines).collect()
        })
    }

    /// An answer of the server's: the first and the last line, from 1, of each block.
    fn answer(blocks: &[(u32, u32)]) -> Value {
        let block = |(first, last): &(u32, u32)| json!({ "startLine": first - 1, "endLine": last - 1 });
        blocks.iter().map(block).collect()
    }

    #[gpui_kit::test]
    fn the_blocks_are_the_servers(cx: &mut TestAppContext) {
        let (client, server) = StandIn::client();
        let fixture = Fixture::open_with(cx, Some(client));
        server.answer("textDocument/foldingRange", answer(&[(3, 4), (2, 6)]));
        fixture.open_file(cx, "game.bas", PROGRAM);
        assert_eq!(blocks(&fixture, cx), [(2, 6), (3, 4)]);
    }

    #[gpui_kit::test]
    fn the_blocks_move_at_once_and_the_server_is_asked_again(cx: &mut TestAppContext) {
        let (client, server) = StandIn::client();
        let fixture = Fixture::open_with(cx, Some(client));
        server.answer("textDocument/foldingRange", answer(&[(2, 6), (3, 4)]));
        fixture.open_file(cx, "game.bas", PROGRAM);
        server.answer("textDocument/foldingRange", answer(&[(3, 8)]));
        fixture.type_first(cx, "\n");
        assert_eq!(blocks(&fixture, cx), [(3, 7), (4, 5)], "a line above them");
        for key in ["down", "down", "down", "enter"] {
            fixture.press(cx, key);
        }
        assert_eq!(blocks(&fixture, cx), [(3, 8), (4, 6)], "a line in the loop");
        cx.executor().advance_clock(TYPING_PAUSE);
        cx.run_until_parked();
        assert_eq!(blocks(&fixture, cx), [(3, 8)], "the server's answer");
    }

    #[gpui_kit::test]
    fn the_blocks_are_asked_for_once_the_newest_text_is_parsed(cx: &mut TestAppContext) {
        let (client, server) = StandIn::client();
        let fixture = Fixture::open_with(cx, Some(client));
        fixture.open_file(cx, "game.bas", PROGRAM);
        let asked = server.sent("textDocument/foldingRange").len();
        server.hold("textDocument/selectionRange");
        fixture.type_first(cx, "\n");
        cx.executor().advance_clock(TYPING_PAUSE);
        cx.run_until_parked();
        assert_eq!(server.sent("textDocument/foldingRange").len(), asked);
        server.release(json!([]));
        cx.run_until_parked();
        assert_eq!(server.sent("textDocument/foldingRange").len(), asked + 1);
    }

    #[gpui_kit::test]
    fn a_folded_block_stays_folded_under_a_new_line(cx: &mut TestAppContext) {
        let (client, server) = StandIn::client();
        let fixture = Fixture::open_with(cx, Some(client));
        server.answer("textDocument/foldingRange", answer(&[(2, 6), (3, 4)]));
        fixture.open_file(cx, "game.bas", PROGRAM);
        let hidden = |cx: &mut TestAppContext| -> Vec<usize> {
            fixture.with(cx, |_, cx| {
                let editor = fixture.ide.read(cx).editor().read(cx);
                (1..=8).filter(|line| editor.row_bounds(line - 1).is_none()).collect()
            })
        };
        fixture.with(cx, |_, cx| {
            let editor = fixture.ide.read(cx).editor().clone();
            editor.update(cx, |editor, cx| editor.set_folded(2, true, cx));
        });
        cx.run_until_parked();
        assert_eq!(hidden(cx), [4]);
        server.answer("textDocument/foldingRange", answer(&[(3, 7), (4, 5)]));
        fixture.type_first(cx, "\n");
        assert_eq!(hidden(cx), [5], "before the answer");
        cx.executor().advance_clock(TYPING_PAUSE);
        cx.run_until_parked();
        assert_eq!(hidden(cx), [5], "after it");
    }

    #[gpui_kit::test]
    fn a_block_goes_with_its_first_line(cx: &mut TestAppContext) {
        let (client, server) = StandIn::client();
        let fixture = Fixture::open_with(cx, Some(client));
        server.answer("textDocument/foldingRange", answer(&[(2, 6), (3, 4)]));
        fixture.open_file(cx, "game.bas", PROGRAM);
        // Lines 1 and 2, and the start of line 3.
        fixture.click_code(cx);
        for key in ["ctrl-home", "shift-down", "shift-down", "shift-right", "delete"] {
            fixture.press(cx, key);
        }
        assert!(fixture.code(cx).starts_with(" FOR"));
        assert_eq!(blocks(&fixture, cx), []);
    }

    #[gpui_kit::test]
    fn a_server_that_refuses_gives_no_blocks(cx: &mut TestAppContext) {
        let (client, server) = StandIn::client();
        server.refuse("textDocument/foldingRange", "unknown");
        let fixture = Fixture::open_with(cx, Some(client));
        fixture.open_file(cx, "game.bas", PROGRAM);
        assert_eq!(blocks(&fixture, cx), []);
    }
}
