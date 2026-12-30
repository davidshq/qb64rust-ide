//! Tests of the tools that rest on the language server, in the whole window. A stand-in answers for the server, with what
//! `qb64rust lsp` answered for the same code on 2026-12-23.

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::TestAppContext;
use gpui_kit::component::input::GoToDefinition;
use gpui_kit::test::TestWindowExt;
use serde_json::{Value, json};

use crate::lsp_client::{StandIn, file_uri};
use crate::window_tests::{Fixture, SAVE};

/// The main file of the tests' program.
const GAME: &str = "'$INCLUDE:'turn.bm'\ngreet \"Ann\", 2\nSUB greet (who$, times)\nPRINT who$\nEND SUB\n";
/// Its include file.
const TURN: &str = "FUNCTION total\n    greet \"Bob\", 1\nEND FUNCTION\n";

/// Ctrl, or Cmd on macOS, with a key.
fn ctrl(key: &str) -> String {
    let modifier = if cfg!(target_os = "macos") { "cmd" } else { "ctrl" };
    format!("{modifier}-{key}")
}

/// Opens the window with a stand-in for the server.
fn open(cx: &mut TestAppContext) -> (Fixture, Arc<StandIn>) {
    let (client, server) = StandIn::client();
    (Fixture::open_with(cx, Some(client)), server)
}

/// Opens it with `game.bas` open and `turn.bm` only on disk.
fn open_game(cx: &mut TestAppContext) -> (Fixture, Arc<StandIn>) {
    let (fixture, server) = open(cx);
    fixture.write("turn.bm", TURN);
    fixture.open_file(cx, "game.bas", GAME);
    (fixture, server)
}

/// The address of a file of the scratch folder.
fn uri(fixture: &Fixture, name: &str) -> String {
    file_uri(&fixture.scratch.0.join(name))
}

/// A range in one line, from 0 as the server counts.
fn range(line: u32, from: u32, to: u32) -> Value {
    json!({ "start": { "line": line, "character": from }, "end": { "line": line, "character": to } })
}

/// The server's symbol for a SUB (6) or FUNCTION (12).
fn symbol(uri: &str, name: &str, kind: u32, line: u32, column: u32) -> Value {
    let end = column + name.len() as u32;
    json!({ "name": name, "kind": kind, "location": { "uri": uri, "range": range(line, column, end) } })
}

/// The two symbols of the program, the include file's first.
fn symbols(fixture: &Fixture) -> Value {
    json!([
        symbol(&uri(fixture, "turn.bm"), "total", 12, 0, 9),
        symbol(&uri(fixture, "game.bas"), "greet", 6, 2, 4),
    ])
}

/// Puts the cursor at a line and column, both from 1.
fn go_to(fixture: &Fixture, cx: &mut TestAppContext, line: u32, column: u32) {
    fixture.click_code(cx);
    fixture.press(cx, "ctrl-home");
    for _ in 1..line {
        fixture.press(cx, "down");
    }
    for _ in 1..column {
        fixture.press(cx, "right");
    }
    assert_eq!(fixture.cursor(cx), (line, column));
}

/// Types into what has the keys.
fn type_text(fixture: &Fixture, cx: &mut TestAppContext, text: &str) {
    fixture.with(cx, |window, cx| window.input(text, cx));
    cx.run_until_parked();
}

/// Whether an element is drawn.
fn shown(fixture: &Fixture, cx: &mut TestAppContext, id: &'static str) -> bool {
    fixture.with(cx, |window, _| window.try_find(id).is_some())
}

/// Clicks an element that has a number, such as the first use.
fn click(fixture: &Fixture, cx: &mut TestAppContext, id: &'static str, ix: usize) {
    fixture.with(cx, |window, cx| window.click((id, ix), cx));
    cx.run_until_parked();
}

/// The labels of the rows of the SUBs list, in order.
fn list(fixture: &Fixture, cx: &mut TestAppContext) -> Vec<String> {
    let row = |window: &gpui_kit::Window, ix: usize| {
        let found = window
            .try_find(("sub-file", ix))
            .or_else(|| window.try_find(("sub", ix)));
        found.map(|row| row.label().unwrap_or_default().to_string())
    };
    fixture.with(cx, |window, _| (0..).map_while(|ix| row(window, ix)).collect())
}

/// The status line's text.
fn status(fixture: &Fixture, cx: &mut TestAppContext) -> String {
    fixture.label(cx, "status")
}

/// The contents of a file on disk.
fn on_disk(fixture: &Fixture, name: &str) -> String {
    std::fs::read_to_string(fixture.scratch.0.join(name)).unwrap()
}

/// Says that the server has parsed a file, and lets the pause after it pass.
fn parsed(cx: &mut TestAppContext, server: &StandIn, file: &Path) {
    let params = json!({ "uri": file_uri(file), "diagnostics": [] });
    server.notify("textDocument/publishDiagnostics", params);
    cx.run_until_parked();
    cx.executor().advance_clock(Duration::from_millis(150));
    cx.run_until_parked();
}

// The menus and keys.

#[gpui_kit::test]
fn the_menus_hold_the_code_tools_with_their_keys(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    fixture.click_code(cx);
    for (menu, item) in [
        ("Edit", "Rename…"),
        ("Edit", "Quick Fix…"),
        ("Edit", "Format This File"),
        ("Edit", "Parameter Hint"),
        ("Search", "Find All Uses"),
        ("View", "Outline"),
    ] {
        fixture.open_menu(cx, menu);
        let items = fixture.menu_items(cx);
        assert!(items.iter().any(|found| found == item), "{item} is not in {items:?}");
        fixture.press(cx, "escape");
    }
    fixture.open_menu(cx, "Edit");
    let painted = fixture.painted(cx);
    assert!(painted.iter().any(|text| text == "F2"), "F2 is not in {painted:?}");
}

#[gpui_kit::test]
fn without_a_server_the_tools_say_what_is_missing(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    fixture.click_code(cx);
    for key in ["f2", "shift-f12", "shift-alt-f", &ctrl("shift-space")] {
        fixture.press(cx, "x");
        fixture.press(cx, key);
        let status = status(&fixture, cx);
        assert!(status.contains("QB64RUST"), "{key}: {status}");
    }
    fixture.press(cx, &ctrl("shift-o"));
    let list = fixture.text_in(cx, "left-panel");
    assert!(list.contains("not running"), "{list}");
}

// The SUBs list.

#[gpui_kit::test]
fn the_list_holds_the_subs_of_both_files_the_front_one_first(cx: &mut TestAppContext) {
    let (fixture, server) = open_game(cx);
    server.answer("workspace/symbol", symbols(&fixture));
    fixture.press(cx, &ctrl("shift-o"));
    assert_eq!(
        list(&fixture, cx),
        ["game.bas", "SUB greet", "turn.bm", "FUNCTION total"]
    );
}

#[gpui_kit::test]
fn a_new_sub_appears_after_the_parse(cx: &mut TestAppContext) {
    let (fixture, server) = open_game(cx);
    server.answer("workspace/symbol", json!([]));
    fixture.press(cx, &ctrl("shift-o"));
    let says = fixture.text_in(cx, "left-panel");
    assert!(says.contains("No SUB or FUNCTION"), "{says}");
    server.answer("workspace/symbol", symbols(&fixture));
    parsed(cx, &server, &fixture.scratch.0.join("game.bas"));
    assert_eq!(list(&fixture, cx).len(), 4);
}

#[gpui_kit::test]
fn the_list_asks_for_nothing_while_the_outline_is_closed(cx: &mut TestAppContext) {
    let (fixture, server) = open_game(cx);
    assert!(!shown(&fixture, cx, "outline"));
    parsed(cx, &server, &fixture.scratch.0.join("game.bas"));
    assert!(server.sent("workspace/symbol").is_empty());
}

#[gpui_kit::test]
fn a_click_opens_the_file_of_a_sub_and_go_back_returns(cx: &mut TestAppContext) {
    let (fixture, server) = open_game(cx);
    server.answer("workspace/symbol", symbols(&fixture));
    fixture.press(cx, &ctrl("shift-o"));
    // Row 0 is the heading of game.bas, 1 greet, 2 the heading of turn.bm, 3 total.
    click(&fixture, cx, "sub", 3);
    assert_eq!(fixture.files(cx), "game.bas [turn.bm]");
    assert_eq!(fixture.cursor(cx), (1, 10));
    assert!(shown(&fixture, cx, "left-panel"), "the panel stays open");
    fixture.press(
        cx,
        if cfg!(target_os = "macos") {
            "ctrl--"
        } else {
            "alt-left"
        },
    );
    assert_eq!(fixture.files(cx), "[game.bas] turn.bm");
}

#[gpui_kit::test]
fn typing_part_of_a_name_and_enter_goes_to_it(cx: &mut TestAppContext) {
    let (fixture, server) = open_game(cx);
    server.answer("workspace/symbol", symbols(&fixture));
    fixture.press(cx, &ctrl("shift-o"));
    type_text(&fixture, cx, "TOT");
    assert_eq!(list(&fixture, cx), ["turn.bm", "FUNCTION total"]);
    fixture.press(cx, "enter");
    assert_eq!(fixture.files(cx), "game.bas [turn.bm]");
    assert_eq!(fixture.cursor(cx), (1, 10));
}

// All uses.

/// The places of `greet`: its definition, and a use in each file.
fn uses(fixture: &Fixture) -> Value {
    json!([
        { "uri": uri(fixture, "game.bas"), "range": range(1, 0, 5) },
        { "uri": uri(fixture, "game.bas"), "range": range(2, 4, 9) },
        { "uri": uri(fixture, "turn.bm"), "range": range(1, 4, 9) },
    ])
}

#[gpui_kit::test]
fn all_uses_are_listed_and_a_click_goes_to_one(cx: &mut TestAppContext) {
    let (fixture, server) = open_game(cx);
    server.answer("textDocument/references", uses(&fixture));
    go_to(&fixture, cx, 3, 6);
    fixture.press(cx, "shift-f12");
    let sent = server.sent("textDocument/references").pop().unwrap();
    assert_eq!(sent["position"], json!({ "line": 2, "character": 5 }));
    assert_eq!(sent["context"]["includeDeclaration"], true);
    assert_eq!(fixture.label(cx, "left-panel"), "Search");
    let title = fixture.label(cx, "find-title");
    assert!(title.contains("greet: 3 uses in 2 files"), "{title}");
    let lines = [0usize, 1, 2].map(|ix| {
        fixture.with(cx, |window, _| {
            window.find(("use", ix)).label().unwrap_or_default().to_string()
        })
    });
    assert_eq!(
        lines,
        [
            "game.bas, line 2: greet \"Ann\", 2",
            "game.bas, line 3: SUB greet (who$, times)",
            "turn.bm, line 2: greet \"Bob\", 1",
        ]
    );
    click(&fixture, cx, "use", 2);
    assert_eq!(fixture.files(cx), "game.bas [turn.bm]");
    assert_eq!(fixture.cursor(cx), (2, 5));
}

#[gpui_kit::test]
fn no_uses_open_no_panel(cx: &mut TestAppContext) {
    let (fixture, server) = open_game(cx);
    server.answer("textDocument/references", Value::Null);
    go_to(&fixture, cx, 4, 2);
    fixture.press(cx, "shift-f12");
    assert!(status(&fixture, cx).contains("No uses of PRINT were found"));
    assert_eq!(fixture.label(cx, "left-panel"), "Files");
}

#[gpui_kit::test]
fn a_use_after_an_emoji_is_reached(cx: &mut TestAppContext) {
    let (fixture, server) = open(cx);
    let file = fixture.open_file(cx, "a.bas", "PRINT \"\u{1F389}\"; total\n");
    let place = json!([{ "uri": file_uri(&file), "range": range(0, 12, 17) }]);
    server.answer("textDocument/references", place);
    fixture.click_code(cx);
    fixture.press(cx, "shift-f12");
    click(&fixture, cx, "use", 0);
    type_text(&fixture, cx, "|");
    assert_eq!(fixture.code(cx), "PRINT \"\u{1F389}\"; |total\n");
}

#[gpui_kit::test]
fn a_definition_after_an_emoji_is_reached(cx: &mut TestAppContext) {
    let (fixture, server) = open(cx);
    let file = fixture.write("b.bm", "PRINT \"\u{1F389}\": DIM total\n");
    fixture.open_file(cx, "a.bas", "total\n");
    let place = json!([{ "uri": file_uri(&file), "range": range(0, 16, 21) }]);
    server.answer("textDocument/definition", place);
    fixture.click_code(cx);
    fixture.press(cx, "ctrl-home");
    fixture.with(cx, |window, cx| window.dispatch_action(Box::new(GoToDefinition), cx));
    cx.run_until_parked();
    type_text(&fixture, cx, "|");
    assert_eq!(fixture.code(cx), "PRINT \"\u{1F389}\": DIM |total\n");
}

#[gpui_kit::test]
fn uses_of_a_text_changed_meanwhile_are_not_listed(cx: &mut TestAppContext) {
    let (fixture, server) = open_game(cx);
    server.hold("textDocument/references");
    go_to(&fixture, cx, 2, 1);
    fixture.press(cx, "shift-f12");
    fixture.type_first(cx, "' new\n");
    server.release(uses(&fixture));
    cx.run_until_parked();
    assert_eq!(fixture.label(cx, "left-panel"), "Files");
    let status = status(&fixture, cx);
    assert!(status.contains("changed meanwhile"), "{status}");
}

// Rename.

/// The edit that renames `greet` to `hello` in both files.
fn renamed(fixture: &Fixture) -> Value {
    let edit = |line, from, to| json!({ "range": range(line, from, to), "newText": "hello" });
    json!({ "changes": {
        uri(fixture, "game.bas"): [edit(1, 0, 5), edit(2, 4, 9)],
        uri(fixture, "turn.bm"): [edit(1, 4, 9)],
    } })
}

/// Puts the cursor on `greet` and presses F2.
fn ask_name(fixture: &Fixture, cx: &mut TestAppContext, server: &StandIn) {
    server.answer("textDocument/prepareRename", range(2, 4, 9));
    go_to(fixture, cx, 3, 6);
    fixture.press(cx, "f2");
    assert_eq!(fixture.label(cx, "rename"), "Rename greet to");
}

#[gpui_kit::test]
fn a_rename_changes_both_files_and_saves_neither(cx: &mut TestAppContext) {
    let (fixture, server) = open_game(cx);
    server.answer("textDocument/rename", renamed(&fixture));
    ask_name(&fixture, cx, &server);
    // The old name is selected, so typing replaces it.
    type_text(&fixture, cx, "hello");
    fixture.press(cx, "enter");
    assert!(!shown(&fixture, cx, "rename"), "the question closes");
    let sent = server.sent("textDocument/rename");
    assert_eq!(sent.len(), 2, "asked again after turn.bm was opened");
    assert_eq!(sent[1]["newName"], "hello");
    assert_eq!(sent[1]["position"], json!({ "line": 2, "character": 4 }));
    assert_eq!(fixture.files(cx), "[game.bas*] turn.bm*");
    assert_eq!(fixture.code(cx), GAME.replace("greet", "hello"));
    assert_eq!(fixture.cursor(cx).0, 3, "the cursor stays in its line");
    assert!(status(&fixture, cx).contains("greet is now hello: 3 places in 2 files, not saved yet"));
    assert_eq!(on_disk(&fixture, "game.bas"), GAME);
    assert_eq!(on_disk(&fixture, "turn.bm"), TURN);

    fixture.press(cx, &ctrl("z"));
    assert_eq!(fixture.code(cx), GAME, "one Undo takes back every use in the file");
    assert_eq!(fixture.files(cx), "[game.bas] turn.bm*");
    assert_eq!(fixture.cursor(cx), (3, 6), "the cursor is where it was");
    type_text(&fixture, cx, "X");
    assert_eq!(
        fixture.code(cx),
        GAME.replace("SUB greet", "SUB gXreet"),
        "a key replaces nothing"
    );
}

#[gpui_kit::test]
fn esc_leaves_the_name_and_the_cursor(cx: &mut TestAppContext) {
    let (fixture, server) = open_game(cx);
    ask_name(&fixture, cx, &server);
    type_text(&fixture, cx, "hello");
    fixture.press(cx, "escape");
    assert!(!shown(&fixture, cx, "rename"));
    assert!(server.sent("textDocument/rename").is_empty());
    assert_eq!(fixture.code(cx), GAME);
    assert_eq!(fixture.cursor(cx), (3, 6));
    type_text(&fixture, cx, "X");
    assert!(fixture.code(cx).contains("gXreet"), "the code has the keys again");
}

#[gpui_kit::test]
fn a_refused_name_leaves_the_question_open(cx: &mut TestAppContext) {
    let (fixture, server) = open_game(cx);
    server.refuse("textDocument/rename", "`total` is already the name of `total`");
    ask_name(&fixture, cx, &server);
    type_text(&fixture, cx, "total");
    fixture.press(cx, "enter");
    assert_eq!(fixture.label(cx, "rename"), "`total` is already the name of `total`");
    assert_eq!(fixture.files(cx), "[game.bas]");
    // Another name can be tried.
    server.answer("textDocument/rename", renamed(&fixture));
    fixture.press(cx, &ctrl("a"));
    type_text(&fixture, cx, "hello");
    fixture.press(cx, "enter");
    assert_eq!(fixture.files(cx), "[game.bas*] turn.bm*");
}

#[gpui_kit::test]
fn a_word_with_no_name_opens_no_question(cx: &mut TestAppContext) {
    let (fixture, server) = open_game(cx);
    server.refuse("textDocument/prepareRename", "there is no name to rename here");
    go_to(&fixture, cx, 4, 2);
    fixture.press(cx, "f2");
    assert!(!shown(&fixture, cx, "rename"));
    assert!(status(&fixture, cx).contains("there is no name to rename here"));
}

#[gpui_kit::test]
fn a_file_that_cannot_be_read_stops_the_whole_rename(cx: &mut TestAppContext) {
    let (fixture, server) = open_game(cx);
    server.answer("textDocument/rename", renamed(&fixture));
    std::fs::remove_file(fixture.scratch.0.join("turn.bm")).unwrap();
    ask_name(&fixture, cx, &server);
    type_text(&fixture, cx, "hello");
    fixture.press(cx, "enter");
    let says = fixture.label(cx, "rename");
    assert!(says.contains("turn.bm could not be read"), "{says}");
    assert_eq!(fixture.files(cx), "[game.bas]");
    assert_eq!(fixture.code(cx), GAME);
}

/// A key typed in the code while the server works out the rename: neither file is changed.
#[gpui_kit::test]
fn a_rename_of_a_text_changed_meanwhile_changes_no_file(cx: &mut TestAppContext) {
    let (fixture, server) = open_game(cx);
    fixture.open_file(cx, "turn.bm", TURN);
    fixture.with(cx, |window, cx| {
        window.within("file-tabs").within("tabs-inner").click(0usize, cx)
    });
    server.hold("textDocument/rename");
    ask_name(&fixture, cx, &server);
    type_text(&fixture, cx, "hello");
    fixture.press(cx, "enter");
    fixture.type_first(cx, "X");
    server.release(renamed(&fixture));
    cx.run_until_parked();
    assert_eq!(fixture.files(cx), "[game.bas*] turn.bm");
    assert_eq!(fixture.code(cx), format!("X{GAME}"));
    let says = fixture.label(cx, "rename");
    assert!(says.contains("game.bas was changed meanwhile"), "{says}");
}

// Format.

/// The server's answer to a format: one edit of the whole file.
fn laid_out() -> (String, Value) {
    let new = GAME.replace("PRINT who$", "    PRINT who$");
    let whole = json!({ "start": { "line": 0, "character": 0 }, "end": { "line": 5, "character": 0 } });
    (new.clone(), json!([{ "range": whole, "newText": new }]))
}

#[gpui_kit::test]
fn a_format_is_one_undo_and_keeps_the_line(cx: &mut TestAppContext) {
    let (fixture, server) = open_game(cx);
    let (new, answer) = laid_out();
    server.answer("textDocument/formatting", answer);
    go_to(&fixture, cx, 5, 2);
    fixture.press(cx, "shift-alt-f");
    assert_eq!(fixture.code(cx), new);
    assert_eq!(fixture.cursor(cx), (5, 2));
    assert_eq!(on_disk(&fixture, "game.bas"), GAME);
    assert!(status(&fixture, cx).contains("game.bas was formatted"));
    fixture.press(cx, &ctrl("z"));
    assert_eq!(fixture.code(cx), GAME);
}

#[gpui_kit::test]
fn a_file_laid_out_already_says_so(cx: &mut TestAppContext) {
    let (fixture, server) = open_game(cx);
    server.answer("textDocument/formatting", json!([]));
    fixture.press(cx, "shift-alt-f");
    assert_eq!(fixture.files(cx), "[game.bas]");
    assert!(status(&fixture, cx).contains("game.bas is formatted already"));
}

/// The server's reason and its empty answer, in either order.
#[gpui_kit::test]
fn a_refused_format_gives_the_reason(cx: &mut TestAppContext) {
    let (fixture, server) = open_game(cx);
    let why = "The program was not formatted: game.bas, line 1: expected `)`";
    let message = json!({ "type": 1, "message": why });
    server.hold("textDocument/formatting");
    for reason_first in [true, false] {
        fixture.press(cx, "shift-alt-f");
        if reason_first {
            server.notify("window/showMessage", message.clone());
            cx.run_until_parked();
            server.release(json!([]));
        } else {
            server.release(json!([]));
            cx.run_until_parked();
            server.notify("window/showMessage", message.clone());
        }
        cx.run_until_parked();
        let status = status(&fixture, cx);
        assert!(status.contains(why), "{reason_first}: {status}");
        assert_eq!(fixture.code(cx), GAME);
    }
}

#[gpui_kit::test]
fn a_letter_typed_before_the_answer_stops_the_format(cx: &mut TestAppContext) {
    let (fixture, server) = open_game(cx);
    server.hold("textDocument/formatting");
    fixture.press(cx, "shift-alt-f");
    fixture.type_first(cx, "X");
    server.release(laid_out().1);
    cx.run_until_parked();
    assert_eq!(fixture.code(cx), format!("X{GAME}"));
    let status = status(&fixture, cx);
    assert!(status.contains("game.bas was changed meanwhile"), "{status}");
}

/// The formatter's new line at the end of the file is no place that a later cursor may be taken for.
#[gpui_kit::test]
fn a_new_line_added_at_the_end_moves_no_later_cursor(cx: &mut TestAppContext) {
    let (fixture, server) = open(cx);
    fixture.open_file(cx, "a.bas", "Print 1");
    let edit = json!({ "range": range(0, 7, 7), "newText": "\n" });
    server.answer("textDocument/formatting", json!([edit]));
    fixture.click_code(cx);
    fixture.press(cx, "ctrl-home");
    fixture.press(cx, "shift-alt-f");
    assert_eq!(fixture.code(cx), "Print 1\n");
    go_to(&fixture, cx, 1, 7);
    type_text(&fixture, cx, "2");
    assert_eq!(fixture.code(cx), "Print 21\n");
    assert_eq!(fixture.cursor(cx), (1, 8), "after the typed 2");
}

// Quick fixes.

/// Whether the menu of quick fixes is open.
fn menu_open(fixture: &Fixture, cx: &mut TestAppContext) -> bool {
    cx.update(|cx| {
        let ide = fixture.ide.read(cx);
        ide.editor().read(cx).code_action_menu_state().open
    })
}

#[gpui_kit::test]
fn a_fix_with_its_edit_is_made_and_undone(cx: &mut TestAppContext) {
    let (fixture, server) = open(cx);
    let code = "ENUM Hue\n    red\nEND ENUM\n";
    let file = fixture.open_file(cx, "hue.bas", code);
    let error = json!({
        "range": range(0, 0, 4),
        "severity": 1,
        "message": "ENUM needs $EXTENSIONS:ENUM",
        "data": { "extension": "ENUM" },
    });
    let errors = json!({ "uri": file_uri(&file), "diagnostics": [error] });
    server.notify("textDocument/publishDiagnostics", errors);
    cx.run_until_parked();
    let line = json!({ "range": range(0, 0, 0), "newText": "$EXTENSIONS:ENUM\n" });
    server.answer(
        "textDocument/codeAction",
        json!([{
            "title": "Add the line `$EXTENSIONS:ENUM`",
            "kind": "quickfix",
            "edit": { "changes": { file_uri(&file): [line] } },
        }]),
    );
    go_to(&fixture, cx, 1, 3);
    fixture.press(cx, &ctrl("."));
    let sent = server.sent("textDocument/codeAction").pop().unwrap();
    assert_eq!(sent["context"]["diagnostics"][0]["data"]["extension"], "ENUM");
    assert_eq!(sent["range"], range(0, 2, 2));
    assert!(menu_open(&fixture, cx));
    fixture.press(cx, "enter");
    assert_eq!(fixture.code(cx), format!("$EXTENSIONS:ENUM\n{code}"));
    assert_eq!(fixture.cursor(cx), (2, 3));
    fixture.press(cx, &ctrl("z"));
    assert_eq!(fixture.code(cx), code);
    assert_eq!(fixture.cursor(cx), (1, 3));
}

#[gpui_kit::test]
fn a_fix_without_its_edit_is_resolved_when_chosen(cx: &mut TestAppContext) {
    let (fixture, server) = open(cx);
    let file = fixture.open_file(cx, "one.bas", "IF x THEN PRINT x\n");
    let action = json!({ "title": "Convert to block IF", "kind": "refactor.rewrite", "data": { "n": 7 } });
    server.answer("textDocument/codeAction", json!([action]));
    let block = json!({ "range": range(0, 0, 17), "newText": "IF x THEN\n    PRINT x\nEND IF" });
    let mut resolved = action.clone();
    resolved["edit"] = json!({ "changes": { file_uri(&file): [block] } });
    server.answer("codeAction/resolve", resolved);
    fixture.click_code(cx);
    fixture.press(cx, "ctrl-home");
    fixture.choose(cx, "Edit", "Quick Fix…");
    assert!(server.sent("codeAction/resolve").is_empty(), "only the chosen one");
    fixture.press(cx, "enter");
    assert_eq!(server.sent("codeAction/resolve")[0]["data"]["n"], 7);
    assert_eq!(fixture.code(cx), "IF x THEN\n    PRINT x\nEND IF\n");
}

#[gpui_kit::test]
fn no_quick_fix_says_so(cx: &mut TestAppContext) {
    let (fixture, server) = open_game(cx);
    server.answer("textDocument/codeAction", json!([]));
    fixture.click_code(cx);
    fixture.press(cx, &ctrl("."));
    assert!(status(&fixture, cx).contains("There is no quick fix here"));
    assert!(!menu_open(&fixture, cx));
}

// The check at a save.

#[gpui_kit::test]
fn a_save_asks_for_the_whole_check(cx: &mut TestAppContext) {
    let (fixture, server) = open_game(cx);
    fixture.type_first(cx, "' ");
    assert!(server.sent("qb64rust/check").is_empty());
    fixture.press(cx, SAVE);
    let sent = server.sent("qb64rust/check");
    assert_eq!(sent, [json!({ "uri": uri(&fixture, "game.bas") })]);
}

// The parameter hint.

/// The server's answer inside a call of `greet`, at the argument with this number.
fn greet_help(argument: u32) -> Value {
    json!({
        "activeParameter": argument,
        "activeSignature": 0,
        "signatures": [{
            "label": "SUB greet (who$, times)",
            "parameters": [{ "label": [11, 15] }, { "label": [17, 22] }],
        }],
    })
}

/// Types the start of a call at the start of the code, which shows the hint.
fn start_call(fixture: &Fixture, cx: &mut TestAppContext, server: &StandIn) {
    server.answer("textDocument/signatureHelp", greet_help(1));
    fixture.type_first(cx, "greet \"Ann\", \n");
    assert!(
        !shown(fixture, cx, "parameter-hint"),
        "a new line is no start of an argument"
    );
    fixture.press(cx, "left");
    type_text(fixture, cx, " ");
    assert_eq!(
        fixture.label(cx, "parameter-hint"),
        "SUB greet (who$, times); now times"
    );
}

#[gpui_kit::test]
fn a_blank_in_a_call_shows_the_hint_and_esc_only_closes_it(cx: &mut TestAppContext) {
    let (fixture, server) = open_game(cx);
    start_call(&fixture, cx, &server);
    let (code, cursor) = (fixture.code(cx), fixture.cursor(cx));
    fixture.press(cx, "escape");
    assert!(!shown(&fixture, cx, "parameter-hint"));
    assert_eq!((fixture.code(cx), fixture.cursor(cx)), (code, cursor));
    // The menu's command shows it again.
    fixture.choose(cx, "Edit", "Parameter Hint");
    assert!(shown(&fixture, cx, "parameter-hint"));
}

#[gpui_kit::test]
fn the_hint_follows_the_cursor_out_of_the_call(cx: &mut TestAppContext) {
    let (fixture, server) = open_game(cx);
    start_call(&fixture, cx, &server);
    server.answer("textDocument/signatureHelp", greet_help(0));
    fixture.press(cx, "left");
    assert_eq!(fixture.label(cx, "parameter-hint"), "SUB greet (who$, times); now who$");
    server.answer("textDocument/signatureHelp", Value::Null);
    fixture.press(cx, "down");
    assert!(!shown(&fixture, cx, "parameter-hint"));
    let asked = server.sent("textDocument/signatureHelp").len();
    fixture.press(cx, "down");
    assert_eq!(
        server.sent("textDocument/signatureHelp").len(),
        asked,
        "a closed hint asks no more"
    );
}

#[gpui_kit::test]
fn another_tab_closes_the_hint(cx: &mut TestAppContext) {
    let (fixture, server) = open_game(cx);
    start_call(&fixture, cx, &server);
    fixture.open_file(cx, "turn.bm", TURN);
    assert!(!shown(&fixture, cx, "parameter-hint"));
}

/// The answer comes when the cursor has left the call: the hint is asked for again, at the new place.
#[gpui_kit::test]
fn a_late_hint_is_for_the_cursor_as_it_is_then(cx: &mut TestAppContext) {
    let (fixture, server) = open_game(cx);
    server.hold("textDocument/signatureHelp");
    fixture.type_first(cx, "greet ");
    fixture.press(cx, "down");
    server.release(greet_help(0));
    cx.run_until_parked();
    assert!(!shown(&fixture, cx, "parameter-hint"));
    server.release(Value::Null);
    cx.run_until_parked();
    assert!(!shown(&fixture, cx, "parameter-hint"));
}

#[gpui_kit::test]
fn typing_on_before_the_answer_still_shows_the_hint(cx: &mut TestAppContext) {
    let (fixture, server) = open_game(cx);
    server.hold("textDocument/signatureHelp");
    fixture.type_first(cx, "greet ");
    type_text(&fixture, cx, "x");
    server.release(greet_help(0));
    cx.run_until_parked();
    server.release(greet_help(0));
    cx.run_until_parked();
    assert!(shown(&fixture, cx, "parameter-hint"));
}

#[gpui_kit::test]
fn backspace_to_a_blank_shows_no_hint(cx: &mut TestAppContext) {
    let (fixture, server) = open_game(cx);
    fixture.type_first(cx, "greet x");
    server.answer("textDocument/signatureHelp", greet_help(0));
    fixture.press(cx, "backspace");
    assert!(!shown(&fixture, cx, "parameter-hint"));
}

#[gpui_kit::test]
fn a_blank_typed_over_a_selection_shows_the_hint(cx: &mut TestAppContext) {
    let (fixture, server) = open_game(cx);
    fixture.type_first(cx, "greetxyz");
    for _ in 0..3 {
        fixture.press(cx, "shift-left");
    }
    server.answer("textDocument/signatureHelp", greet_help(0));
    type_text(&fixture, cx, " ");
    assert!(shown(&fixture, cx, "parameter-hint"));
}
