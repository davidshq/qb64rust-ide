//! Tests of the breakpoints in the window. They follow the scenarios of the spec `breakpoints` of the OpenSpec change
//! `debugger`, on the fixture of `window_tests.rs`. What needs a program that runs is in `debugging_tests.rs`.

use gpui_kit::component::input::{GutterColumn, InputHitArea};
use gpui_kit::test::{TestEventExt, TestWindowExt};
use gpui_kit::{MouseButton, Pixels, Point, TestAppContext, point, px};

use serde_json::json;

use crate::lsp_client::StandIn;
use crate::window_tests::{Fixture, SAVE};

/// Eight lines, the last six a block that folds.
const EIGHT: &str = "a = 1\nb = 2\nIF a THEN\n  c = 3\n  d = 4\n  e = 5\n  f = 6\nEND IF\n";

/// What the margin of the file in front shows: `5●` for a breakpoint on line 5, `5○` for one that the program does not
/// have, `5→|` for the line that runs next and `5↵|` for one that waits for a call. The `|` is the line's background.
pub fn margin(fixture: &Fixture, cx: &mut TestAppContext) -> String {
    fixture.with(cx, |_, cx| fixture.ide.read(cx).margin_shown(cx))
}

/// A point in the column `column` of the margin, beside the line `line`, from 1.
fn place(fixture: &Fixture, cx: &mut TestAppContext, line: usize, column: GutterColumn) -> Point<Pixels> {
    fixture.with(cx, |_, cx| {
        let state = fixture.ide.read(cx).editor().read(cx);
        let row = state.row_bounds(line - 1).expect("the line is in view");
        let points = (0..200).map(|x| point(row.left() + px(x as f32), row.center().y));
        let inside: Vec<_> = points
            .filter(|at| {
                let area = state.hit_test(*at).map(|hit| hit.area);
                matches!(area, Some(InputHitArea::Gutter { column: Some(found), .. }) if found == column)
            })
            .collect();
        *inside
            .get(inside.len() / 2)
            .unwrap_or_else(|| panic!("no {column:?} beside line {line}"))
    })
}

/// Clicks beside a line.
fn click_beside(fixture: &Fixture, cx: &mut TestAppContext, line: usize, column: GutterColumn) {
    let at = place(fixture, cx, line, column);
    fixture.with(cx, |window, cx| {
        window.pointer_down(at, MouseButton::Left, cx);
        window.pointer_up(at, MouseButton::Left, cx);
    });
    cx.run_until_parked();
}

/// Puts the cursor on a line of the file in front, from 1.
pub fn go_to_line(fixture: &Fixture, cx: &mut TestAppContext, line: usize) {
    fixture.click_code(cx);
    fixture.press(cx, "ctrl-home");
    for _ in 1..line {
        fixture.press(cx, "down");
    }
}

/// Sets a breakpoint on a line of the file in front, or removes it.
pub fn f9(fixture: &Fixture, cx: &mut TestAppContext, line: usize) {
    go_to_line(fixture, cx, line);
    fixture.press(cx, "f9");
}

#[gpui_kit::test]
fn f9_sets_a_breakpoint_and_removes_it(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    fixture.open_file(cx, "game.bas", EIGHT);
    f9(&fixture, cx, 5);
    assert_eq!(margin(&fixture, cx), "5●");
    fixture.press(cx, "f9");
    assert_eq!(margin(&fixture, cx), "");
    fixture.choose(cx, "Debug", "Breakpoint on This Line");
    assert_eq!(margin(&fixture, cx), "5●");
}

#[gpui_kit::test]
fn a_click_in_the_margin_leaves_the_cursor(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    fixture.open_file(cx, "game.bas", EIGHT);
    go_to_line(&fixture, cx, 1);
    click_beside(&fixture, cx, 8, GutterColumn::LineNumbers);
    assert_eq!(margin(&fixture, cx), "8●");
    assert_eq!(fixture.cursor(cx), (1, 1));
    click_beside(&fixture, cx, 8, GutterColumn::Icons);
    assert_eq!(margin(&fixture, cx), "", "a click on the mark removes it");
}

#[gpui_kit::test]
fn a_click_on_a_fold_icon_sets_none(cx: &mut TestAppContext) {
    let (client, server) = StandIn::client();
    server.answer("textDocument/foldingRange", json!([{ "startLine": 2, "endLine": 6 }]));
    let fixture = Fixture::open_with(cx, Some(client));
    fixture.open_file(cx, "game.bas", EIGHT);
    // The icon is drawn beside the cursor's line.
    go_to_line(&fixture, cx, 3);
    click_beside(&fixture, cx, 3, GutterColumn::FoldIcons);
    assert_eq!(margin(&fixture, cx), "");
    let shown = |line: usize, cx: &mut TestAppContext| {
        fixture.with(cx, |_, cx| {
            let editor = fixture.ide.read(cx).editor().read(cx);
            editor.row_bounds(line - 1).is_some()
        })
    };
    let lines: Vec<usize> = (1..=8).filter(|line| shown(*line, cx)).collect();
    assert_eq!(lines, [1, 2, 3, 8], "the block is folded, and its last line stays");
}

#[gpui_kit::test]
fn a_breakpoint_goes_with_its_line(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    fixture.open_file(cx, "game.bas", EIGHT);
    f9(&fixture, cx, 5);
    fixture.type_first(cx, "z = 0\n");
    assert_eq!(margin(&fixture, cx), "6●");
    fixture.choose(cx, "Edit", "Undo");
    assert_eq!(margin(&fixture, cx), "5●");
    // The whole line is deleted.
    go_to_line(&fixture, cx, 5);
    fixture.press(cx, "shift-down");
    fixture.press(cx, "delete");
    assert!(!fixture.code(cx).contains("d = 4"));
    assert_eq!(margin(&fixture, cx), "");
}

#[gpui_kit::test]
fn breakpoints_are_there_after_a_restart(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    let path = fixture.open_file(cx, "game.bas", EIGHT);
    f9(&fixture, cx, 5);
    f9(&fixture, cx, 2);
    let fixture = fixture.restart(cx);
    assert_eq!(margin(&fixture, cx), "2● 5●");

    // Its tab is closed and opened again.
    fixture.press(cx, "ctrl-w");
    assert_eq!(margin(&fixture, cx), "");
    fixture.dialogs.answer(path);
    fixture.choose(cx, "File", "Open…");
    assert_eq!(margin(&fixture, cx), "2● 5●");

    let fixture = fixture.restart_after(cx, |folder| {
        std::fs::write(folder.join("game.bas"), "a = 1\nb = 2\nc = 3").unwrap();
    });
    assert_eq!(margin(&fixture, cx), "2●", "the file became shorter");
}

#[gpui_kit::test]
fn changes_that_are_not_saved_leave_the_breakpoints_of_the_file(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    let path = fixture.open_file(cx, "game.bas", EIGHT);
    f9(&fixture, cx, 5);
    fixture.type_first(cx, "z = 0\n");
    fixture.dialogs.answer_close(crate::setup::CloseAnswer::DontSave);
    fixture.press(cx, "ctrl-w");
    fixture.dialogs.answer(path);
    fixture.choose(cx, "File", "Open…");
    assert_eq!(margin(&fixture, cx), "5●");
}

#[gpui_kit::test]
fn the_first_save_takes_them_along(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    fixture.press(cx, "ctrl-n");
    fixture.type_first(cx, "a = 1\nb = 2\n");
    f9(&fixture, cx, 2);
    fixture.dialogs.answer(fixture.scratch.0.join("new.bas"));
    fixture.press(cx, SAVE);
    assert_eq!(fixture.label(cx, "program-name"), "new.bas");
    assert_eq!(margin(&fixture, cx), "2●");
    let fixture = fixture.restart(cx);
    assert_eq!(margin(&fixture, cx), "2●");
}

#[gpui_kit::test]
fn save_as_leaves_those_of_the_old_file(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    let old = fixture.open_file(cx, "game.bas", EIGHT);
    f9(&fixture, cx, 5);
    fixture.type_first(cx, "z = 0\n");
    fixture.dialogs.answer(fixture.scratch.0.join("two.bas"));
    fixture.choose(cx, "File", "Save As…");
    assert_eq!(margin(&fixture, cx), "6●");
    fixture.dialogs.answer(old);
    fixture.choose(cx, "File", "Open…");
    assert_eq!(margin(&fixture, cx), "5●");
}

#[gpui_kit::test]
fn the_list_goes_to_a_breakpoint_of_a_closed_file(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    fixture.open_file(cx, "turn.bm", format!("{}  total = 1\n", "x = 1\n".repeat(87)));
    f9(&fixture, cx, 88);
    fixture.press(cx, "ctrl-w");
    fixture.open_file(cx, "game.bas", EIGHT);
    f9(&fixture, cx, 2);
    fixture.choose(cx, "View", "Run and Debug");
    let rows = fixture.with(cx, |window, _| {
        [0usize, 1].map(|ix| window.find(("breakpoint", ix)).label().unwrap_or_default().to_string())
    });
    assert_eq!(rows, ["game.bas, line 2: b = 2", "turn.bm, line 88: total = 1"]);
    fixture.with(cx, |window, cx| window.click(("breakpoint", 1usize), cx));
    cx.run_until_parked();
    assert_eq!(fixture.files(cx), "game.bas [turn.bm]");
    assert_eq!(fixture.cursor(cx).0, 88);
}

#[gpui_kit::test]
fn the_list_removes_one_and_the_menu_all(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    fixture.open_file(cx, "game.bas", EIGHT);
    for line in [2, 5, 8] {
        f9(&fixture, cx, line);
    }
    fixture.choose(cx, "View", "Run and Debug");
    fixture.with(cx, |window, cx| window.click(("remove-breakpoint", 1usize), cx));
    cx.run_until_parked();
    assert_eq!(margin(&fixture, cx), "2● 8●");
    fixture.choose(cx, "Debug", "Remove All Breakpoints");
    assert_eq!(margin(&fixture, cx), "");
    let list = fixture.text_in(cx, "left-panel");
    assert!(list.contains("No breakpoint"), "{list}");
}
