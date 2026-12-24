//! Tests of the help while typing, in the whole window. A stand-in answers for the server, with what `qb64rust lsp`
//! answers for the same code.

use std::sync::Arc;

use gpui_kit::TestAppContext;
use gpui_kit::test::TestWindowExt;
use serde_json::{Value, json};

use crate::lsp_client::{StandIn, file_uri};
use crate::window_tests::{Fixture, Scratch};

const ENTER: &str = "textDocument/onTypeFormatting";
const TIDY: &str = "textDocument/rangeFormatting";

/// The key that comments lines out and in.
const COMMENT: &str = if cfg!(target_os = "macos") { "cmd-/" } else { "ctrl-/" };
/// The key that takes a change back.
const UNDO: &str = if cfg!(target_os = "macos") { "cmd-z" } else { "ctrl-z" };

/// Opens the window with a stand-in that has two snippets, and with tidying as `tidy` says.
fn open(cx: &mut TestAppContext, tidy: bool) -> (Fixture, Arc<StandIn>) {
    let (client, server) = StandIn::client();
    server.answer(
        "qb64rust/snippets",
        json!([
            { "name": "DO", "prefix": "do", "description": "DO ... LOOP", "body": "DO\n\t$0\nLOOP UNTIL ${1:condition}" },
            {
                "name": "FUNCTION", "prefix": "function", "description": "A FUNCTION",
                "body": "FUNCTION ${1:F} (${2})\n\t$0\n\t${1:F} = ${3:0}\nEND FUNCTION",
            },
        ]),
    );
    let scratch = Scratch::new();
    if tidy {
        std::fs::create_dir_all(scratch.0.join("data")).unwrap();
        let settings = r#"{ "typing": { "tidy_lines": true } }"#;
        std::fs::write(scratch.0.join("data/settings.json"), settings).unwrap();
    }
    (Fixture::open_in(cx, scratch, Some(client)), server)
}

/// Types into the code.
fn type_text(fixture: &Fixture, cx: &mut TestAppContext, text: &str) {
    fixture.with(cx, |window, cx| window.input(text, cx));
    cx.run_until_parked();
}

/// Opens `a.bas` with this text, the cursor at the end of its line `line`, from 1.
fn open_at(fixture: &Fixture, cx: &mut TestAppContext, text: &str, line: u32) {
    fixture.open_file(cx, "a.bas", text);
    fixture.click_code(cx);
    fixture.press(cx, "ctrl-home");
    for _ in 1..line {
        fixture.press(cx, "down");
    }
    fixture.press(cx, "end");
}

/// An edit that replaces columns of one line, from 0.
fn edit(line: u32, from: u32, to: u32, new: &str) -> Value {
    json!({
        "range": { "start": { "line": line, "character": from }, "end": { "line": line, "character": to } },
        "newText": new,
    })
}

/// Says that the server has parsed `a.bas`, with an error or none.
fn parsed(fixture: &Fixture, cx: &mut TestAppContext, server: &StandIn, error: bool) {
    let mut errors = vec![];
    if error {
        errors.push(json!({
            "severity": 1, "message": "`FOR` without `NEXT`",
            "range": { "start": { "line": 0, "character": 0 }, "end": { "line": 0, "character": 1 } },
        }));
    }
    let uri = file_uri(&fixture.scratch.0.join("a.bas"));
    let params = json!({ "uri": uri, "diagnostics": errors });
    server.notify("textDocument/publishDiagnostics", params);
    cx.run_until_parked();
}

// Comments.

#[gpui_kit::test]
fn the_key_comments_the_selected_lines_out_and_in(cx: &mut TestAppContext) {
    let (fixture, _) = open(cx, false);
    let code = "CLS\n  PRINT 1\nEND\n";
    open_at(&fixture, cx, code, 1);
    fixture.press(cx, "shift-down");
    fixture.press(cx, COMMENT);
    assert_eq!(fixture.code(cx), "' CLS\n'   PRINT 1\nEND\n");
    // The same lines are still selected.
    fixture.press(cx, COMMENT);
    assert_eq!(fixture.code(cx), code);
    fixture.choose(cx, "Edit", "Comment or Uncomment");
    assert_eq!(fixture.code(cx), "' CLS\n'   PRINT 1\nEND\n");
    fixture.press(cx, UNDO);
    assert_eq!(fixture.code(cx), code, "one Undo takes it back");
}

#[gpui_kit::test]
fn the_cursors_line_is_enough(cx: &mut TestAppContext) {
    let (fixture, _) = open(cx, false);
    open_at(&fixture, cx, "CLS\nPRINT 1\n", 2);
    fixture.press(cx, COMMENT);
    assert_eq!(fixture.code(cx), "CLS\n' PRINT 1\n");
    assert_eq!(fixture.cursor(cx), (2, 10));
}

// The closing line of a block.

#[gpui_kit::test]
fn enter_adds_the_closing_line_below_the_cursor(cx: &mut TestAppContext) {
    let (fixture, server) = open(cx, false);
    open_at(&fixture, cx, "FOR i = 1 TO 3\nPRINT 1\n", 1);
    server.answer(ENTER, json!([edit(1, 0, 0, "    "), edit(2, 0, 0, "NEXT\n")]));
    fixture.press(cx, "enter");
    assert_eq!(fixture.code(cx), "FOR i = 1 TO 3\n    \nNEXT\nPRINT 1\n");
    assert_eq!(fixture.cursor(cx), (2, 5));
    let asked = &server.sent(ENTER)[0];
    assert_eq!(asked["position"], json!({ "line": 1, "character": 0 }));
    assert_eq!(asked["ch"], "\n");
    fixture.press(cx, UNDO);
    assert_eq!(
        fixture.code(cx),
        "FOR i = 1 TO 3\n\nPRINT 1\n",
        "one Undo takes it back"
    );
}

#[gpui_kit::test]
fn the_closing_line_at_the_end_of_the_text_leaves_the_cursor(cx: &mut TestAppContext) {
    let (fixture, server) = open(cx, false);
    open_at(&fixture, cx, "DO", 1);
    server.answer(ENTER, json!([edit(1, 0, 0, "    "), edit(1, 0, 0, "\nLOOP")]));
    fixture.press(cx, "enter");
    assert_eq!(fixture.code(cx), "DO\n    \nLOOP");
    assert_eq!(fixture.cursor(cx), (2, 5));
}

/// The answer comes after the next letters: they stay, and so does the cursor.
#[gpui_kit::test]
fn typing_on_before_the_answer_keeps_what_was_typed(cx: &mut TestAppContext) {
    let (fixture, server) = open(cx, false);
    open_at(&fixture, cx, "DO\nEND\n", 1);
    server.hold(ENTER);
    fixture.press(cx, "enter");
    type_text(&fixture, cx, "CLS");
    server.release(json!([edit(1, 0, 0, "    "), edit(2, 0, 0, "LOOP\n")]));
    cx.run_until_parked();
    assert_eq!(fixture.code(cx), "DO\nCLS\nLOOP\nEND\n");
    assert_eq!(fixture.cursor(cx), (2, 4));
}

#[gpui_kit::test]
fn a_cursor_moved_down_before_the_answer_stays_in_its_line(cx: &mut TestAppContext) {
    let (fixture, server) = open(cx, false);
    open_at(&fixture, cx, "DO\nEND\n", 1);
    server.hold(ENTER);
    fixture.press(cx, "enter");
    fixture.press(cx, "down");
    server.release(json!([edit(1, 0, 0, "    "), edit(2, 0, 0, "LOOP\n")]));
    cx.run_until_parked();
    assert_eq!(fixture.code(cx), "DO\n\nLOOP\nEND\n");
    assert_eq!(fixture.cursor(cx), (4, 1), "at `END`");
}

/// In a very large program the answer takes seconds, and the user may have closed the block meanwhile.
#[gpui_kit::test]
fn an_answer_after_the_line_was_ended_adds_nothing(cx: &mut TestAppContext) {
    let (fixture, server) = open(cx, false);
    open_at(&fixture, cx, "DO\nEND\n", 1);
    server.hold(ENTER);
    fixture.press(cx, "enter");
    type_text(&fixture, cx, "CLS\nLOOP");
    assert_eq!(
        server.sent(ENTER).len(),
        1,
        "the answer is still that of the first Enter"
    );
    server.release(json!([edit(1, 0, 0, "    "), edit(2, 0, 0, "LOOP\n")]));
    cx.run_until_parked();
    assert_eq!(fixture.code(cx), "DO\nCLS\nLOOP\nEND\n");
}

#[gpui_kit::test]
fn a_change_elsewhere_before_the_answer_drops_it(cx: &mut TestAppContext) {
    let (fixture, server) = open(cx, false);
    open_at(&fixture, cx, "DO\nEND\n", 1);
    server.hold(ENTER);
    fixture.press(cx, "enter");
    fixture.press(cx, UNDO);
    server.release(json!([edit(1, 0, 0, "    "), edit(2, 0, 0, "LOOP\n")]));
    cx.run_until_parked();
    assert_eq!(fixture.code(cx), "DO\nEND\n");
}

/// A `qb64rust` older than the question refuses it.
#[gpui_kit::test]
fn a_server_without_the_question_adds_nothing(cx: &mut TestAppContext) {
    let (fixture, server) = open(cx, false);
    open_at(&fixture, cx, "DO\n", 1);
    server.refuse(ENTER, "unknown method");
    fixture.press(cx, "enter");
    assert_eq!(fixture.code(cx), "DO\n\n");
    assert!(!fixture.label(cx, "status").contains("unknown"));
}

// Snippets.

#[gpui_kit::test]
fn a_snippet_is_chosen_and_filled_in(cx: &mut TestAppContext) {
    let (fixture, _) = open(cx, false);
    open_at(&fixture, cx, "CLS\n  \nEND\n", 2);
    type_text(&fixture, cx, "fun");
    fixture.press(cx, "enter");
    assert_eq!(
        fixture.code(cx),
        "CLS\n  FUNCTION F ()\n      \n      F = 0\n  END FUNCTION\nEND\n"
    );
    // The name is selected in both its places.
    type_text(&fixture, cx, "Sum");
    fixture.press(cx, "tab");
    type_text(&fixture, cx, "a");
    fixture.press(cx, "tab");
    type_text(&fixture, cx, "a");
    let filled = "CLS\n  FUNCTION Sum (a)\n      \n      Sum = a\n  END FUNCTION\nEND\n";
    assert_eq!(fixture.code(cx), filled);
    fixture.press(cx, "shift-tab");
    fixture.press(cx, "tab");
    fixture.press(cx, "tab");
    assert_eq!(fixture.cursor(cx), (3, 7), "the last place");
    // The snippet is done, so Tab indents again.
    fixture.press(cx, "tab");
    assert_eq!(fixture.cursor(cx), (3, 11));
}

#[gpui_kit::test]
fn a_word_typed_in_full_is_the_first_in_the_list(cx: &mut TestAppContext) {
    let (fixture, server) = open(cx, false);
    server.answer(
        "textDocument/completion",
        json!([{ "label": "DO" }, { "label": "DOUBLE" }]),
    );
    open_at(&fixture, cx, "\n", 1);
    type_text(&fixture, cx, "do");
    fixture.press(cx, "enter");
    assert_eq!(fixture.code(cx), "DO\n    \nLOOP UNTIL condition\n");
    type_text(&fixture, cx, "x");
    assert_eq!(fixture.code(cx), "DO\n    \nLOOP UNTIL x\n");
}

/// With the list still open, Enter would choose `THEN` from it, and no block would be closed.
#[gpui_kit::test]
fn enter_after_a_name_typed_in_full_is_a_new_line(cx: &mut TestAppContext) {
    let (fixture, server) = open(cx, false);
    server.answer("textDocument/completion", json!([{ "label": "THEN" }]));
    open_at(&fixture, cx, "IF x \n", 1);
    for letter in ["t", "h", "e", "n"] {
        type_text(&fixture, cx, letter);
    }
    fixture.press(cx, "enter");
    assert_eq!(fixture.code(cx), "IF x then\n\n");
    assert_eq!(server.sent(ENTER).len(), 1);
}

#[gpui_kit::test]
fn a_word_inside_a_line_is_no_snippet(cx: &mut TestAppContext) {
    let (fixture, server) = open(cx, false);
    server.answer("textDocument/completion", json!([{ "label": "DOUBLE" }]));
    open_at(&fixture, cx, "DIM x AS \n", 1);
    type_text(&fixture, cx, "do");
    fixture.press(cx, "enter");
    assert_eq!(fixture.code(cx), "DIM x AS DOUBLE\n");
}

#[gpui_kit::test]
fn esc_or_another_line_ends_the_snippet(cx: &mut TestAppContext) {
    let (fixture, _) = open(cx, false);
    for leave in ["escape", "up"] {
        open_at(&fixture, cx, "CLS\n\n", 2);
        type_text(&fixture, cx, "do");
        fixture.press(cx, "enter");
        let code = fixture.code(cx);
        assert_eq!(code, "CLS\nDO\n    \nLOOP UNTIL condition\n");
        fixture.press(cx, leave);
        assert_eq!(fixture.code(cx), code, "{leave} leaves the text");
        fixture.press(cx, "home");
        fixture.press(cx, "tab");
        assert_ne!(fixture.code(cx), code, "Tab after {leave} indents");
        fixture.press(cx, UNDO);
        fixture.press(cx, UNDO);
        fixture.press(cx, "ctrl-a");
        type_text(&fixture, cx, "x");
        fixture.press(cx, "backspace");
        type_text(&fixture, cx, "CLS\n\n");
        fixture.press(cx, crate::window_tests::SAVE);
    }
}

// Tidying.

#[gpui_kit::test]
fn a_line_is_tidied_when_the_cursor_leaves_it(cx: &mut TestAppContext) {
    let (fixture, server) = open(cx, true);
    open_at(&fixture, cx, "x=0\nprint x\nEND\n", 2);
    parsed(&fixture, cx, &server, false);
    // The server lays out each line of the range; the first was not typed in.
    server.answer(TIDY, json!([edit(0, 0, 3, "x = 0"), edit(1, 0, 9, "Print x+1")]));
    type_text(&fixture, cx, "+1");
    assert!(server.sent(TIDY).is_empty(), "not while the cursor is in it");
    fixture.press(cx, "down");
    assert_eq!(fixture.code(cx), "x=0\nPrint x+1\nEND\n");
    let asked = &server.sent(TIDY)[0]["range"];
    assert_eq!(asked["start"], json!({ "line": 1, "character": 0 }));
    assert_eq!(asked["end"], json!({ "line": 1, "character": 9 }));
    fixture.press(cx, "up");
    fixture.press(cx, "down");
    assert_eq!(server.sent(TIDY).len(), 1, "a line that was not typed in is left alone");
}

#[gpui_kit::test]
fn the_added_closing_line_is_tidied_too(cx: &mut TestAppContext) {
    let (fixture, server) = open(cx, true);
    open_at(&fixture, cx, "for i=1 to \nEND\n", 1);
    type_text(&fixture, cx, "3");
    server.answer(ENTER, json!([edit(1, 0, 0, "    "), edit(2, 0, 0, "next\n")]));
    fixture.press(cx, "enter");
    server.answer(TIDY, json!([edit(0, 0, 12, "For i = 1 To 3"), edit(2, 0, 4, "Next")]));
    parsed(&fixture, cx, &server, false);
    assert_eq!(fixture.code(cx), "For i = 1 To 3\n    \nNext\nEND\n");
    assert_eq!(fixture.cursor(cx), (2, 5));
}

#[gpui_kit::test]
fn tidying_is_off_until_the_setting_turns_it_on(cx: &mut TestAppContext) {
    let (fixture, server) = open(cx, false);
    open_at(&fixture, cx, "print 1\nEND\n", 1);
    parsed(&fixture, cx, &server, false);
    type_text(&fixture, cx, "2");
    fixture.press(cx, "down");
    assert!(server.sent(TIDY).is_empty());
}

#[gpui_kit::test]
fn a_line_waits_until_the_program_has_no_error(cx: &mut TestAppContext) {
    let (fixture, server) = open(cx, true);
    open_at(&fixture, cx, "for i=1 to 3\n\n", 1);
    parsed(&fixture, cx, &server, true);
    type_text(&fixture, cx, "0");
    fixture.press(cx, "down");
    type_text(&fixture, cx, "next");
    assert!(server.sent(TIDY).is_empty());
    server.answer(TIDY, json!([edit(0, 0, 13, "For i = 1 To 30")]));
    parsed(&fixture, cx, &server, false);
    assert_eq!(fixture.code(cx), "For i = 1 To 30\nnext\n");
    assert_eq!(fixture.cursor(cx), (2, 5));
}

/// The errors known when the cursor leaves the line can be those of an older text. The server then refuses, and the line
/// must not be forgotten.
#[gpui_kit::test]
fn a_line_the_server_refuses_is_asked_for_again(cx: &mut TestAppContext) {
    let (fixture, server) = open(cx, true);
    open_at(&fixture, cx, "print 1\n\n", 1);
    parsed(&fixture, cx, &server, false);
    server.hold(TIDY);
    type_text(&fixture, cx, "+");
    // The report of a parse that began before the `+`.
    parsed(&fixture, cx, &server, false);
    fixture.press(cx, "down");
    let refusal = json!({ "type": 1, "message": "The program was not formatted" });
    server.notify("window/showMessage", refusal);
    cx.run_until_parked();
    server.release(json!([]));
    cx.run_until_parked();
    // An error in an include file is refused too, and no report about this file says so.
    fixture.press(cx, "down");
    assert_eq!(server.sent(TIDY).len(), 1, "a move of the cursor does not ask again");
    parsed(&fixture, cx, &server, true);
    assert_eq!(server.sent(TIDY).len(), 1, "it waits while there is an error");
    parsed(&fixture, cx, &server, false);
    assert_eq!(server.sent(TIDY).len(), 2);
    server.release(json!([edit(0, 0, 8, "Print 1 +")]));
    cx.run_until_parked();
    assert_eq!(fixture.code(cx), "Print 1 +\n\n");
    // An empty answer with no refusal says that the line is tidy.
    parsed(&fixture, cx, &server, false);
    assert_eq!(server.sent(TIDY).len(), 2);
}

/// The text changes before the answer: the line is asked for again after the next parse.
#[gpui_kit::test]
fn a_late_answer_is_dropped_and_asked_for_again(cx: &mut TestAppContext) {
    let (fixture, server) = open(cx, true);
    open_at(&fixture, cx, "print 1\n\n", 1);
    parsed(&fixture, cx, &server, false);
    type_text(&fixture, cx, "2");
    server.hold(TIDY);
    fixture.press(cx, "down");
    type_text(&fixture, cx, "c");
    server.release(json!([edit(0, 0, 8, "Print 12")]));
    cx.run_until_parked();
    assert_eq!(fixture.code(cx), "print 12\nc\n");
    parsed(&fixture, cx, &server, false);
    server.release(json!([edit(0, 0, 8, "Print 12")]));
    cx.run_until_parked();
    assert_eq!(fixture.code(cx), "Print 12\nc\n");
}

#[gpui_kit::test]
fn undo_takes_the_tidying_back_for_good(cx: &mut TestAppContext) {
    let (fixture, server) = open(cx, true);
    open_at(&fixture, cx, "print 1\nEND\n", 1);
    parsed(&fixture, cx, &server, false);
    server.answer(TIDY, json!([edit(0, 0, 8, "Print 12")]));
    type_text(&fixture, cx, "2");
    fixture.press(cx, "down");
    assert_eq!(fixture.code(cx), "Print 12\nEND\n");
    fixture.press(cx, UNDO);
    assert_eq!(fixture.code(cx), "print 12\nEND\n");
    fixture.press(cx, "up");
    fixture.press(cx, "down");
    parsed(&fixture, cx, &server, false);
    assert_eq!(fixture.code(cx), "print 12\nEND\n");
}

/// Why a line could not be tidied is no answer to a command, so the status line does not say it.
#[gpui_kit::test]
fn the_servers_reason_is_not_shown(cx: &mut TestAppContext) {
    let (fixture, server) = open(cx, true);
    open_at(&fixture, cx, "print 1\n\n", 1);
    parsed(&fixture, cx, &server, false);
    type_text(&fixture, cx, "2");
    server.hold(TIDY);
    fixture.press(cx, "down");
    server.notify(
        "window/showMessage",
        json!({ "type": 1, "message": "The program was not formatted" }),
    );
    cx.run_until_parked();
    server.release(json!([]));
    cx.run_until_parked();
    assert!(!fixture.label(cx, "status").contains("not formatted"));
}

#[gpui_kit::test]
fn a_wrong_setting_is_named(cx: &mut TestAppContext) {
    let scratch = Scratch::new();
    std::fs::create_dir_all(scratch.0.join("data")).unwrap();
    let settings = r#"{ "typing": { "tidy_lines": "yes" } }"#;
    std::fs::write(scratch.0.join("data/settings.json"), settings).unwrap();
    let fixture = Fixture::open_in(cx, scratch, None);
    assert!(
        fixture
            .label(cx, "status")
            .contains("`tidy_lines` must be true or false")
    );
}
