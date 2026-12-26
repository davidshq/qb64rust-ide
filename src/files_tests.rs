//! Tests of the window with several files: tabs, the session, encodings, changes on disk, the history, and what the
//! language server says about each file. They follow the scenarios of the OpenSpec change `files-and-session`, on the
//! fixture of `window_tests.rs`.

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::TestAppContext;
use gpui_kit::component::input::GoToDefinition;
use gpui_kit::test::TestWindowExt;
use serde_json::{Value, json};

use crate::compiler::{Built, Message, Severity};
use crate::lsp_client::{StandIn, file_uri};
use crate::setup::CloseAnswer;
use crate::window_tests::{Fixture, SAVE, Scratch};

/// Opens the window with a stand-in for the language server.
fn open_with_server(cx: &mut TestAppContext) -> (Fixture, Arc<StandIn>) {
    let (client, server) = StandIn::client();
    (Fixture::open_with(cx, Some(client)), server)
}

/// The bytes of a file.
fn bytes(path: &Path) -> Vec<u8> {
    std::fs::read(path).unwrap()
}

/// Goes to the tab with this index, by a click.
fn click_tab(fixture: &Fixture, cx: &mut TestAppContext, ix: usize) {
    fixture.with(cx, |window, cx| {
        window.within("file-tabs").within("tabs-inner").click(ix, cx)
    });
    cx.run_until_parked();
}

/// Whether the row of tabs is drawn.
fn has_tabs(fixture: &Fixture, cx: &mut TestAppContext) -> bool {
    fixture.with(cx, |window, _| window.try_find("tab-row").is_some())
}

/// What the tabs say to a screen reader, in order: the title, and whether the file has unsaved changes.
fn tab_labels(fixture: &Fixture, cx: &mut TestAppContext) -> Vec<String> {
    fixture.with(cx, |window, _| {
        let mut bar = window.within("file-tabs");
        let tabs = bar.within("tabs-inner");
        (0usize..)
            .map_while(|ix| tabs.try_find(ix))
            .filter_map(|tab| tab.label().map(str::to_string))
            .collect()
    })
}

/// The lines of the difference shown in the History tab.
fn difference(fixture: &Fixture, cx: &mut TestAppContext) -> String {
    fixture.with(cx, |window, _| assert!(window.find("difference").visible()));
    cx.update(|cx| fixture.ide.read(cx).difference(cx))
}

/// Chooses an item of the Encoding menu, by its action: the test support opens no submenu.
fn encoding(fixture: &Fixture, cx: &mut TestAppContext, action: impl gpui_kit::Action) {
    fixture.click_code(cx);
    fixture.with(cx, |window, cx| window.dispatch_action(Box::new(action), cx));
    cx.run_until_parked();
}

/// Lets the window look at the files on disk, as it does when it becomes active.
fn come_back(fixture: &Fixture, cx: &mut TestAppContext) {
    let ide = fixture.ide.clone();
    fixture.with(cx, |window, cx| ide.update(cx, |ide, cx| ide.look_at_disks(window, cx)));
    cx.run_until_parked();
}

/// The labels of the versions in the History tab.
fn versions(fixture: &Fixture, cx: &mut TestAppContext) -> usize {
    fixture.with(cx, |window, _| {
        (0usize..)
            .take_while(|ix| window.try_find(("version", *ix)).is_some())
            .count()
    })
}

/// A file's bytes with another time, so that its stamp surely differs.
fn write_later(path: &Path, content: impl AsRef<[u8]>) {
    std::fs::write(path, content).unwrap();
    let later = std::time::SystemTime::now() + Duration::from_secs(5);
    std::fs::File::options()
        .write(true)
        .open(path)
        .unwrap()
        .set_modified(later)
        .unwrap();
}

/// An answer of the server about a declared encoding.
fn declared(encoding: &str, by: Option<&str>) -> Value {
    json!({ "encoding": encoding, "by": by })
}

/// Sends the program a file belongs to.
fn send_program(cx: &mut TestAppContext, server: &StandIn, file: &Path, program: Option<&Path>) {
    let source = if program.is_some() { "disk" } else { "none" };
    server.notify(
        "qb64rust/program",
        json!({ "uri": file_uri(file), "program": program.map(file_uri), "source": source }),
    );
    cx.run_until_parked();
}

/// Sends the server's errors for a file, one for each line given.
fn send_errors(cx: &mut TestAppContext, server: &StandIn, file: &Path, lines: &[u32]) {
    let errors: Vec<Value> = lines
        .iter()
        .map(|line| {
            json!({
                "range": { "start": { "line": line - 1, "character": 0 }, "end": { "line": line - 1, "character": 1 } },
                "severity": 1,
                "message": "expected `)`",
            })
        })
        .collect();
    // The server writes a drive's colon as `%3A`.
    let uri = file_uri(file).replacen("file:///C:", "file:///C%3A", 1);
    server.notify(
        "textDocument/publishDiagnostics",
        json!({ "uri": uri, "diagnostics": errors }),
    );
    cx.run_until_parked();
}

// Tabs.

#[gpui_kit::test]
fn a_second_file_shows_the_tabs(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    fixture.open_file(cx, "game.bas", "PRINT 1\n");
    assert_eq!(
        fixture.files(cx),
        "[game.bas]",
        "the first file takes the place of the first program"
    );
    assert!(!has_tabs(&fixture, cx), "one file has no row of tabs");
    fixture.open_file(cx, "menu.bas", "PRINT 2\n");
    assert_eq!(fixture.files(cx), "game.bas [menu.bas]");
    assert!(has_tabs(&fixture, cx));
}

#[gpui_kit::test]
fn undo_belongs_to_the_file(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    fixture.open_file(cx, "game.bas", "PRINT 1\n");
    fixture.type_first(cx, "X");
    fixture.open_file(cx, "menu.bas", "PRINT 2\n");
    assert_eq!(fixture.files(cx), "game.bas* [menu.bas]");
    click_tab(&fixture, cx, 0);
    assert_eq!(fixture.code(cx), "XPRINT 1\n");
    fixture.choose(cx, "Edit", "Undo");
    assert_eq!(fixture.code(cx), "PRINT 1\n");
    assert_eq!(fixture.files(cx), "[game.bas] menu.bas");
    click_tab(&fixture, cx, 1);
    assert_eq!(fixture.code(cx), "PRINT 2\n");
}

#[gpui_kit::test]
fn two_files_of_one_name_show_their_folders(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    fixture.open_file(cx, "a/main.bas", "PRINT 1\n");
    fixture.open_file(cx, "b/main.bas", "PRINT 2\n");
    assert_eq!(tab_labels(&fixture, cx), ["main.bas (a)", "main.bas (b)"]);
    fixture.type_first(cx, "X");
    assert_eq!(tab_labels(&fixture, cx), ["main.bas (a)", "main.bas (b), unsaved"]);
}

#[gpui_kit::test]
fn a_file_is_open_once(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    let game = fixture.open_file(cx, "game.bas", "PRINT 1\n");
    fixture.type_first(cx, "X");
    fixture.open_file(cx, "menu.bas", "PRINT 2\n");
    fixture.dialogs.answer(game);
    fixture.choose(cx, "File", "Open…");
    assert_eq!(fixture.files(cx), "[game.bas*] menu.bas");
    assert_eq!(fixture.code(cx), "XPRINT 1\n");
}

#[gpui_kit::test]
fn the_tab_keys_go_around_the_ends(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    for name in ["a.bas", "b.bas", "c.bas"] {
        fixture.open_file(cx, name, "PRINT 1\n");
    }
    fixture.press(cx, "ctrl-tab");
    assert_eq!(fixture.files(cx), "[a.bas] b.bas c.bas");
    fixture.press(cx, "ctrl-shift-tab");
    assert_eq!(fixture.files(cx), "a.bas b.bas [c.bas]");
}

#[gpui_kit::test]
fn new_beside_an_open_program(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    fixture.open_file(cx, "game.bas", "PRINT 1\n");
    fixture.type_first(cx, "X");
    fixture.choose(cx, "File", "New");
    assert_eq!(fixture.files(cx), "game.bas* [Untitled]");
    assert_eq!(fixture.code(cx), "");
}

/// The menu gives the keys back when it closes; they must be with the new tab then, not with the hidden one.
#[gpui_kit::test]
fn a_tab_chosen_in_a_menu_has_the_keys(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    fixture.open_file(cx, "game.bas", "PRINT 1");
    fixture.click_code(cx);
    fixture.choose(cx, "File", "New");
    fixture.with(cx, |window, cx| window.input("X", cx));
    assert_eq!(fixture.files(cx), "game.bas [Untitled*]");
    fixture.choose(cx, "View", "Next Tab");
    fixture.with(cx, |window, cx| window.input("Y", cx));
    assert_eq!(fixture.files(cx), "[game.bas*] Untitled*");
    let code = fixture.code(cx);
    fixture.choose(cx, "Search", "Go to Line…");
    fixture.with(cx, |window, cx| window.input("1", cx));
    assert_eq!(fixture.code(cx), code, "the question has the keys");
}

#[gpui_kit::test]
fn closing_a_changed_tab_can_save_it(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    fixture.open_file(cx, "a.bas", "PRINT 1\n");
    let game = fixture.open_file(cx, "game.bas", "PRINT 1\n");
    fixture.type_first(cx, "X");
    fixture.dialogs.answer_close(CloseAnswer::Save);
    fixture.choose(cx, "File", "Close Tab");
    assert_eq!(fixture.dialogs.closed_names(), ["game.bas"]);
    assert_eq!(fixture.files(cx), "[a.bas]");
    assert!(bytes(&game).starts_with(b"XPRINT 1"));
}

#[gpui_kit::test]
fn closing_a_changed_tab_can_throw_the_changes_away(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    let game = fixture.open_file(cx, "game.bas", "PRINT 1\n");
    fixture.type_first(cx, "X");
    fixture.dialogs.answer_close(CloseAnswer::DontSave);
    fixture.choose(cx, "File", "Close Tab");
    assert_eq!(bytes(&game), b"PRINT 1\n");
    assert_eq!(fixture.files(cx), "[Untitled]", "the last tab leaves an empty program");
    assert_eq!(fixture.code(cx), "");
}

#[gpui_kit::test]
fn closing_a_changed_tab_can_be_cancelled(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    fixture.open_file(cx, "game.bas", "PRINT 1\n");
    fixture.type_first(cx, "X");
    fixture.dialogs.answer_close(CloseAnswer::Cancel);
    fixture.choose(cx, "File", "Close Tab");
    assert_eq!(fixture.files(cx), "[game.bas*]");
}

#[gpui_kit::test]
fn a_save_that_writes_nothing_keeps_the_tab(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    fixture.type_first(cx, "X");
    fixture.dialogs.answer_close(CloseAnswer::Save);
    fixture.choose(cx, "File", "Close Tab");
    assert_eq!(
        fixture.dialogs.asked(),
        1,
        "it asked where to save, and that was cancelled"
    );
    assert_eq!(fixture.files(cx), "[Untitled*]");
    assert!(fixture.code(cx).starts_with('X'));
}

#[gpui_kit::test]
fn an_unchanged_tab_closes_with_no_question(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    fixture.open_file(cx, "a.bas", "PRINT 1\n");
    fixture.open_file(cx, "b.bas", "PRINT 1\n");
    fixture.press(cx, "ctrl-w");
    assert_eq!(fixture.files(cx), "[a.bas]");
    let id = 2u64;
    fixture.open_file(cx, "c.bas", "PRINT 1\n");
    fixture.with(cx, |window, cx| window.click(("close-tab", id), cx));
    cx.run_until_parked();
    assert_eq!(fixture.files(cx), "[c.bas]", "the ✕ closes its own tab");
    assert!(fixture.dialogs.closed_names().is_empty());
}

#[gpui_kit::test]
fn a_closed_tab_is_reopened_at_its_cursor(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    fixture.open_file(cx, "game.bas", "PRINT 1\n".repeat(60));
    fixture.click_code(cx);
    go_to_line(&fixture, cx, "40");
    fixture.press(cx, "ctrl-w");
    assert_eq!(fixture.files(cx), "[Untitled]");
    let fixture = fixture.restart(cx);
    fixture.press(cx, "ctrl-shift-t");
    assert_eq!(fixture.files(cx), "[game.bas]");
    assert_eq!(fixture.cursor(cx), (40, 1));
}

#[gpui_kit::test]
fn save_all_writes_the_named_files_and_asks_nothing(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    let game = fixture.open_file(cx, "game.bas", "PRINT 1\n");
    fixture.type_first(cx, "X");
    let turn = fixture.open_file(cx, "turn.bm", "SUB T\n");
    fixture.type_first(cx, "Y");
    fixture.choose(cx, "File", "New");
    fixture.type_first(cx, "Z");
    let asked = fixture.dialogs.asked();
    fixture.choose(cx, "File", "Save All");
    assert_eq!(fixture.files(cx), "game.bas turn.bm [Untitled*]");
    assert!(bytes(&game).starts_with(b"X") && bytes(&turn).starts_with(b"Y"));
    assert_eq!(fixture.dialogs.asked(), asked);
}

// Lines, places and recent files.

/// Asks for a line with Ctrl+G and answers it.
fn go_to_line(fixture: &Fixture, cx: &mut TestAppContext, line: &str) {
    fixture.press(cx, "ctrl-g");
    fixture.with(cx, |window, cx| window.input(line, cx));
    fixture.press(cx, "enter");
}

#[gpui_kit::test]
fn go_to_line_goes_there_or_to_the_last(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    fixture.open_file(cx, "game.bas", vec!["PRINT 1"; 50].join("\n"));
    fixture.click_code(cx);
    go_to_line(&fixture, cx, "12");
    assert_eq!(fixture.cursor(cx), (12, 1));
    go_to_line(&fixture, cx, "120");
    assert_eq!(fixture.cursor(cx), (50, 1));
}

#[gpui_kit::test]
fn go_to_line_needs_a_number_and_esc_closes_it(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    fixture.open_file(cx, "game.bas", "PRINT 1\n".repeat(50));
    fixture.click_code(cx);
    let before = fixture.cursor(cx);
    go_to_line(&fixture, cx, "abc");
    assert_eq!(fixture.cursor(cx), before);
    assert_eq!(fixture.label(cx, "go-to-line"), "Type a line number, such as 120");
    fixture.press(cx, "escape");
    let shown = fixture.with(cx, |window, _| window.try_find("go-to-line").is_some());
    assert!(!shown, "Esc closed the question");
    assert_eq!(fixture.cursor(cx), before);
}

#[gpui_kit::test]
fn a_definition_in_another_file_opens_it_and_back_returns(cx: &mut TestAppContext) {
    let (fixture, server) = open_with_server(cx);
    fixture.open_file(cx, "game.bas", "PRINT 1\n".repeat(99));
    let armies = fixture.write("armies.bm", "' armies\n\nSUB Supply\nEND SUB\n");
    fixture.click_code(cx);
    go_to_line(&fixture, cx, "80");
    server.answer(
        "textDocument/definition",
        json!([{
            "uri": file_uri(&armies),
            "range": { "start": { "line": 2, "character": 4 }, "end": { "line": 2, "character": 10 } },
        }]),
    );
    fixture.with(cx, |window, cx| window.dispatch_action(Box::new(GoToDefinition), cx));
    cx.run_until_parked();
    assert_eq!(fixture.files(cx), "game.bas [armies.bm]");
    assert_eq!(fixture.cursor(cx), (3, 5));
    fixture.press(cx, "alt-left");
    assert_eq!(fixture.files(cx), "[game.bas] armies.bm");
    assert_eq!(fixture.cursor(cx), (80, 1));
    fixture.press(cx, "alt-right");
    assert_eq!(fixture.files(cx), "game.bas [armies.bm]");
    assert_eq!(fixture.cursor(cx), (3, 5));

    fixture.press(cx, "ctrl-w");
    fixture.press(cx, "alt-right");
    assert_eq!(fixture.files(cx), "[game.bas]");
}

#[gpui_kit::test]
fn back_opens_a_file_that_was_closed(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    fixture.open_file(cx, "a.bas", "PRINT 1\n");
    fixture.open_file(cx, "b.bas", "PRINT 2\n");
    click_tab(&fixture, cx, 0);
    fixture.press(cx, "ctrl-w");
    assert_eq!(fixture.files(cx), "[b.bas]");
    fixture.press(cx, "alt-left");
    fixture.press(cx, "alt-left");
    assert_eq!(fixture.files(cx), "b.bas [a.bas]");
}

/// A program never saved is gone with its tab, so Go Back does not open what is left of it in the temporary folder.
#[gpui_kit::test]
fn back_passes_over_a_new_program_that_is_gone(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    fixture.write("untitled/untitled1.bas", "PRINT 0\n");
    fixture.open_file(cx, "a.bas", "PRINT 1\n");
    fixture.press(cx, "alt-left");
    assert_eq!(fixture.files(cx), "[a.bas]", "it took the place of the first program");
    fixture.choose(cx, "File", "New");
    fixture.open_file(cx, "b.bas", "PRINT 2\n");
    fixture.press(cx, "ctrl-shift-tab");
    fixture.press(cx, "ctrl-w");
    fixture.press(cx, "alt-left");
    assert_eq!(fixture.files(cx), "[a.bas] b.bas");
}

#[gpui_kit::test]
fn with_no_jump_back_changes_nothing(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    fixture.click_code(cx);
    let before = fixture.cursor(cx);
    fixture.press(cx, "alt-left");
    assert_eq!((fixture.cursor(cx), fixture.files(cx)), (before, "[Untitled]".into()));
}

#[gpui_kit::test]
fn a_problem_in_an_include_file_opens_it(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    fixture.write("turn.bm", "PRINT 1\n".repeat(100));
    fixture.open_file(cx, "game.bas", "'$INCLUDE:'turn.bm'\n");
    let message = Message {
        file: "turn.bm".into(),
        line: 88,
        column: 1,
        severity: Severity::Error,
        text: "expected `)`".into(),
    };
    let built = Built {
        executable: None,
        messages: vec![message],
        output: String::new(),
    };
    fixture.with(cx, |window, cx| {
        fixture.ide.update(cx, |ide, cx| ide.finish_build(built, window, cx));
    });
    assert_eq!(fixture.label(cx, "status"), "turn.bm, line 88: expected `)`");
    fixture.with(cx, |window, cx| window.click(("problem", 0usize), cx));
    cx.run_until_parked();
    assert_eq!(fixture.files(cx), "game.bas [turn.bm]");
    assert_eq!(fixture.cursor(cx), (88, 1));
}

#[gpui_kit::test]
fn recent_files_are_opened_and_a_missing_one_goes(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    let game = fixture.open_file(cx, "game.bas", "PRINT 1\n");
    let old = fixture.open_file(cx, "old.bas", "PRINT 2\n");
    fixture.press(cx, "ctrl-w");
    fixture.press(cx, "ctrl-w");
    let fixture = fixture.restart_after(cx, |folder| std::fs::remove_file(folder.join("old.bas")).unwrap());
    let recent = |fixture: &Fixture| crate::session::Recent::new(&fixture.scratch.0.join("data")).list();
    assert_eq!(recent(&fixture), [old.clone(), game.clone()]);
    encoding(&fixture, cx, crate::menus::OpenRecent { path: old });
    let status = fixture.label(cx, "status");
    assert!(status.contains("old.bas was not found"), "status: {status}");
    assert_eq!(recent(&fixture), std::slice::from_ref(&game));
    encoding(&fixture, cx, crate::menus::OpenRecent { path: game });
    assert_eq!(fixture.files(cx), "[game.bas]");
}

// What the server says about each file.

#[gpui_kit::test]
fn each_error_goes_to_its_file(cx: &mut TestAppContext) {
    let (fixture, server) = open_with_server(cx);
    let turn = fixture.open_file(cx, "turn.bm", "PRINT (3\n");
    let game = fixture.open_file(cx, "game.bas", "PRINT 1\n");
    send_errors(cx, &server, &turn, &[1]);
    send_errors(cx, &server, &game, &[]);
    assert_eq!(fixture.label(cx, "status"), "OK");
    click_tab(&fixture, cx, 0);
    assert_eq!(fixture.label(cx, "status"), "Line 1: expected `)`");
    click_tab(&fixture, cx, 1);
    assert_eq!(fixture.label(cx, "status"), "OK");
}

#[gpui_kit::test]
fn run_builds_the_program_of_an_include_file_and_saves_its_files(cx: &mut TestAppContext) {
    let (fixture, server) = open_with_server(cx);
    let other = fixture.open_file(cx, "other.bas", "PRINT 0\n");
    fixture.type_first(cx, "Z");
    let game = fixture.open_file(cx, "game.bas", "PRINT 1\n");
    fixture.type_first(cx, "X");
    let turn = fixture.open_file(cx, "turn.bm", "PRINT 2\n");
    fixture.type_first(cx, "Y");
    send_program(cx, &server, &turn, Some(&game));
    assert_eq!(fixture.label(cx, "run-target"), "game.bas");
    fixture.press(cx, "f5");
    assert_eq!(
        cx.update(|cx| fixture.ide.read(cx).built().map(Path::to_path_buf)),
        Some(game.clone())
    );
    assert!(bytes(&game).starts_with(b"X") && bytes(&turn).starts_with(b"Y"));
    assert_eq!(bytes(&other), b"PRINT 0\n", "another program's file is not saved");
    assert_eq!(fixture.files(cx), "other.bas* game.bas [turn.bm]");
}

#[gpui_kit::test]
fn run_builds_a_program_that_is_not_open(cx: &mut TestAppContext) {
    let (fixture, server) = open_with_server(cx);
    let game = fixture.write("game.bas", "PRINT 1\n");
    let turn = fixture.open_file(cx, "turn.bm", "PRINT 2\n");
    send_program(cx, &server, &turn, Some(&game));
    fixture.press(cx, "f5");
    assert_eq!(
        cx.update(|cx| fixture.ide.read(cx).built().map(Path::to_path_buf)),
        Some(game)
    );
}

#[gpui_kit::test]
fn run_builds_nothing_for_an_include_file_no_program_includes(cx: &mut TestAppContext) {
    let (fixture, server) = open_with_server(cx);
    let lib = fixture.open_file(cx, "lib.bm", "PRINT 2\n");
    send_program(cx, &server, &lib, None);
    fixture.press(cx, "f5");
    assert_eq!(
        cx.update(|cx| fixture.ide.read(cx).built().map(Path::to_path_buf)),
        None
    );
    let status = fixture.label(cx, "status");
    assert!(status.contains("No program is known to include lib.bm"), "{status}");
}

/// F5 waits for the build under way, also when the status line says something else by then.
#[gpui_kit::test]
fn a_second_build_waits_for_the_first(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    let game = fixture.open_file(cx, "game.bas", "PRINT 1\n");
    fixture.type_first(cx, "X");
    let missing = fixture.scratch.0.join("missing");
    let compiler = missing.clone();
    fixture.ide.update(cx, |ide, _| ide.set_compiler(compiler));
    // The build does not go on until the test lets it.
    fixture.with(cx, |window, cx| window.press("f5", cx));
    assert!(bytes(&game).starts_with(b"XPRINT"));
    let recent = crate::menus::OpenRecent { path: missing };
    fixture.with(cx, |window, cx| window.dispatch_action(Box::new(recent), cx));
    fixture.with(cx, |window, cx| window.input("Y", cx));
    let status = fixture.label(cx, "status");
    assert!(!status.contains("Building"), "status: {status}");
    fixture.with(cx, |window, cx| window.press("f5", cx));
    assert!(!bytes(&game).contains(&b'Y'), "the second F5 does nothing");
    cx.run_until_parked();
    fixture.press(cx, "f5");
    assert!(bytes(&game).contains(&b'Y'), "after the build F5 works again");
}

#[gpui_kit::test]
fn nothing_is_built_when_a_file_cannot_be_saved(cx: &mut TestAppContext) {
    let (fixture, _server) = open_with_server(cx);
    fixture.open_file(cx, "game.bas", [b'\'', 0xC9, b'\n']);
    fixture.type_first(cx, "'日\n");
    fixture.press(cx, "f5");
    assert_eq!(
        cx.update(|cx| fixture.ide.read(cx).built().map(Path::to_path_buf)),
        None
    );
}

// The session.

#[gpui_kit::test]
fn unsaved_changes_come_back_and_the_file_is_not_written(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    let game = fixture.open_file(cx, "game.bas", "PRINT 1\n");
    fixture.type_first(cx, "X");
    let fixture = fixture.restart(cx);
    assert_eq!(bytes(&game), b"PRINT 1\n");
    assert_eq!(fixture.files(cx), "[game.bas*]");
    assert_eq!(fixture.code(cx), "XPRINT 1\n");
    assert!(fixture.dialogs.closed_names().is_empty());
    fixture.press(cx, SAVE);
    assert!(bytes(&game).starts_with(b"XPRINT 1"));
}

#[gpui_kit::test]
fn exit_with_unsaved_changes_asks_nothing_and_keeps_them(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    let game = fixture.open_file(cx, "game.bas", "PRINT 1\n");
    fixture.type_first(cx, "X");
    fixture.choose(cx, "File", "Exit");
    assert!(cx.update(|cx| cx.windows().is_empty()), "the window is closed");
    assert!(fixture.dialogs.closed_names().is_empty());
    let Fixture { ide, scratch, .. } = fixture;
    drop(ide);
    cx.run_until_parked();
    let fixture = Fixture::open_in(cx, scratch, None);
    assert_eq!(fixture.files(cx), "[game.bas*]");
    assert_eq!(fixture.code(cx), "XPRINT 1\n");
    assert_eq!(bytes(&game), b"PRINT 1\n");
}

#[gpui_kit::test]
fn a_program_never_saved_comes_back(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    fixture.type_first(cx, "X");
    let fixture = fixture.restart(cx);
    assert_eq!(fixture.files(cx), "[Untitled*]");
    assert_eq!(fixture.code(cx), "XPRINT \"Hello, world!\"\n");
    fixture.press(cx, "f5");
    let path = cx.update(|cx| fixture.ide.read(cx).path().to_path_buf());
    assert!(bytes(&path).starts_with(b"X"), "F5 builds it from its own file");
    fixture.press(cx, SAVE);
    assert_eq!(fixture.dialogs.asked(), 1, "Ctrl+S asks where to save it");
}

#[gpui_kit::test]
fn a_file_changed_while_the_ide_was_closed_asks(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    let game = fixture.open_file(cx, "game.bas", "PRINT 1\n");
    fixture.type_first(cx, "X");
    let fixture = fixture.restart_after(cx, |folder| write_later(&folder.join("game.bas"), "PRINT 2\n"));
    assert_eq!(fixture.code(cx), "XPRINT 1\n");
    assert!(fixture.label(cx, "disk-changed").contains("game.bas"));
    fixture.press(cx, SAVE);
    assert_eq!(bytes(&game), b"PRINT 2\n");
}

/// Leaves the first IDE's unsaved text of `game.bas` as a second IDE's too, there as `YPRINT 1`.
fn second_ide(folder: &Path) {
    let sessions = folder.join("data").join("sessions");
    let second = sessions.join("2").join("unsaved");
    std::fs::create_dir_all(&second).unwrap();
    for entry in std::fs::read_dir(sessions.join("1").join("unsaved")).unwrap().flatten() {
        let copy = second.join(entry.file_name());
        std::fs::copy(entry.path(), &copy).unwrap();
        if copy.extension().is_some_and(|end| end == "bas") {
            std::fs::write(&copy, "YPRINT 1\n").unwrap();
        }
    }
}

/// The note about the second text is said beside the question about a file that changed on disk too.
#[gpui_kit::test]
fn a_second_text_is_said_beside_the_question(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    fixture.open_file(cx, "game.bas", "PRINT 1\n");
    fixture.type_first(cx, "X");
    let fixture = fixture.restart_after(cx, |folder| {
        second_ide(folder);
        write_later(&folder.join("game.bas"), "PRINT 2\n");
    });
    assert!(fixture.label(cx, "disk-changed").contains("game.bas"));
    let status = fixture.label(cx, "status");
    assert!(status.contains("game.bas is in an Untitled tab"), "status: {status}");
}

/// The server hears the encoding of a program never saved again after a restart.
#[gpui_kit::test]
fn a_program_never_saved_keeps_its_encoding(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    encoding(&fixture, cx, crate::menus::ConvertToCp437);
    let (client, server) = StandIn::client();
    let fixture = fixture.restart_with(cx, client);
    assert_eq!(fixture.label(cx, "encoding"), "Code page 437");
    let sent = server.sent("qb64rust/documentEncoding");
    assert_eq!(sent.last().unwrap()["encoding"], "cp437");
}

/// Two IDEs left unsaved text of one file: it has one tab, and the second text is not lost.
#[gpui_kit::test]
fn one_file_with_unsaved_text_of_two_ides(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    fixture.open_file(cx, "game.bas", "PRINT 1\n");
    fixture.type_first(cx, "X");
    let fixture = fixture.restart_after(cx, second_ide);
    assert_eq!(fixture.files(cx), "[game.bas*] Untitled*");
    assert_eq!(fixture.code(cx), "XPRINT 1\n");
    let status = fixture.label(cx, "status");
    assert!(status.contains("game.bas is in an Untitled tab"), "status: {status}");
    let fixture = fixture.restart(cx);
    assert_eq!(fixture.files(cx), "[game.bas*] Untitled*");
    click_tab(&fixture, cx, 1);
    assert_eq!(fixture.code(cx), "YPRINT 1\n");
}

#[gpui_kit::test]
fn a_changed_file_that_is_gone_keeps_its_text(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    fixture.open_file(cx, "game.bas", "PRINT 1\n");
    fixture.type_first(cx, "X");
    let fixture = fixture.restart_after(cx, |folder| std::fs::remove_file(folder.join("game.bas")).unwrap());
    assert_eq!(fixture.files(cx), "[game.bas*]");
    assert_eq!(fixture.code(cx), "XPRINT 1\n");
}

/// The IDE is ended two seconds after a line was typed; then after five seconds of typing with no pause.
#[gpui_kit::test]
fn a_killed_ide_loses_at_most_a_few_seconds(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    fixture.type_first(cx, "' kept\n");
    cx.executor().advance_clock(Duration::from_secs(2));
    cx.run_until_parked();
    let scratch = fixture.kill(cx);
    let fixture = Fixture::open_in(cx, scratch, None);
    assert!(fixture.code(cx).starts_with("' kept\n"), "{}", fixture.code(cx));

    for _ in 0..11 {
        fixture.type_first(cx, "Y");
        cx.executor().advance_clock(Duration::from_millis(500));
        cx.run_until_parked();
    }
    let scratch = fixture.kill(cx);
    let fixture = Fixture::open_in(cx, scratch, None);
    assert!(fixture.code(cx).starts_with("YYYY"), "{}", fixture.code(cx));
}

#[gpui_kit::test]
fn work_that_cannot_be_kept_stops_the_close_once(cx: &mut TestAppContext) {
    let scratch = Scratch::new();
    std::fs::write(scratch.0.join("data"), b"a file in the folder's place").unwrap();
    let fixture = Fixture::open_in(cx, scratch, None);
    fixture.open_file(cx, "game.bas", "PRINT 1\n");
    assert!(fixture.click_close(cx), "with nothing unsaved it closes");
    fixture.type_first(cx, "X");
    assert!(!fixture.click_close(cx));
    let status = fixture.label(cx, "status");
    assert!(
        status.contains("The changes to game.bas could not be kept"),
        "status: {status}"
    );
    assert!(fixture.click_close(cx), "the second time it closes");
}

#[gpui_kit::test]
fn the_open_files_come_back_in_their_order(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    for name in ["a.bas", "b.bas", "c.bas"] {
        fixture.open_file(cx, name, "PRINT 1\n".repeat(300));
    }
    click_tab(&fixture, cx, 1);
    fixture.click_code(cx);
    go_to_line(&fixture, cx, "200");
    let top = |fixture: &Fixture, cx: &mut TestAppContext| {
        fixture.with(cx, |_, _| {});
        cx.update(|cx| fixture.ide.read(cx).editor().read(cx).scroll_y_f64())
    };
    let before = top(&fixture, cx);
    assert!(before < 0., "line 200 is in view");
    let fixture = fixture.restart(cx);
    assert_eq!(fixture.files(cx), "a.bas [b.bas] c.bas");
    assert_eq!(fixture.cursor(cx), (200, 1));
    let after = top(&fixture, cx);
    assert!((before - after).abs() < 1., "scrolled to {after}, was {before}");
}

#[gpui_kit::test]
fn an_unchanged_file_that_is_gone_is_named(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    for name in ["a.bas", "b.bas", "c.bas"] {
        fixture.open_file(cx, name, "PRINT 1\n");
    }
    let fixture = fixture.restart_after(cx, |folder| std::fs::remove_file(folder.join("b.bas")).unwrap());
    assert_eq!(fixture.files(cx), "a.bas [c.bas]");
    let status = fixture.label(cx, "status");
    assert!(status.contains("b.bas was not found"), "status: {status}");
}

#[gpui_kit::test]
fn help_opens_after_a_restart_at_the_width_it_had(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    let (columns, _) = cx.update(|cx| fixture.ide.read(cx).panel_groups());
    fixture.choose(cx, "Help", "About");
    fixture.with(cx, |window, cx| {
        columns.update(cx, |state, cx| state.resize_panel(2, gpui_kit::px(500.), window, cx));
    });
    drop(columns);
    let fixture = fixture.restart(cx);
    let open = fixture.with(cx, |window, _| {
        window.try_find("help-panel").is_some_and(|p| p.visible())
    });
    assert!(!open, "no panel is open at the start");
    fixture.choose(cx, "Help", "About");
    let width = fixture.with(cx, |window, _| window.find("help-panel").bounds().size.width);
    assert!(
        (width - gpui_kit::px(500.)).abs() <= gpui_kit::px(1.),
        "Help opened {width:?} wide"
    );
}

// Changes on disk.

#[gpui_kit::test]
fn a_file_changed_elsewhere_is_loaded_again(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    let game = fixture.open_file(cx, "game.bas", "PRINT 1\nPRINT 2\nPRINT 3\n");
    fixture.click_code(cx);
    go_to_line(&fixture, cx, "2");
    write_later(&game, "PRINT 1\nPRINT 22\nPRINT 3\n");
    come_back(&fixture, cx);
    assert_eq!(fixture.code(cx), "PRINT 1\nPRINT 22\nPRINT 3\n");
    assert_eq!(fixture.cursor(cx), (2, 1));
    assert_eq!(fixture.files(cx), "[game.bas]");
    let status = fixture.label(cx, "status");
    assert!(status.contains("loaded again"), "status: {status}");
    fixture.choose(cx, "Edit", "Undo");
    assert_eq!(fixture.code(cx), "PRINT 1\nPRINT 2\nPRINT 3\n");
}

/// Opens `game.bas`, changes it here and elsewhere, and presses Ctrl+S.
fn changed_in_both_places(cx: &mut TestAppContext) -> (Fixture, std::path::PathBuf) {
    let fixture = Fixture::open(cx);
    let game = fixture.open_file(cx, "game.bas", "PRINT 1\n");
    fixture.type_first(cx, "X");
    write_later(&game, "PRINT 2\n");
    fixture.press(cx, SAVE);
    (fixture, game)
}

/// The texts of the versions in the history of a file, the newest first.
fn history_of(fixture: &Fixture, path: &Path) -> Vec<Vec<u8>> {
    let history = crate::history::History::new(&fixture.scratch.0.join("data"), Default::default());
    history.versions(path).iter().map(|v| v.read().unwrap()).collect()
}

#[gpui_kit::test]
fn save_does_not_overwrite_another_programs_change(cx: &mut TestAppContext) {
    let (fixture, game) = changed_in_both_places(cx);
    assert_eq!(bytes(&game), b"PRINT 2\n");
    fixture.with(cx, |window, _| {
        for id in ["keep-mine", "load-disk", "compare-disk"] {
            assert!(window.find(id).visible(), "{id} is shown");
        }
    });
    fixture.press(cx, SAVE);
    fixture.press(cx, "f5");
    assert_eq!(bytes(&game), b"PRINT 2\n", "nothing writes it until the user chooses");
}

/// Save As is a way out of the question: the new file has nothing to do with the other program's change.
#[gpui_kit::test]
fn save_as_ends_the_question(cx: &mut TestAppContext) {
    let (fixture, game) = changed_in_both_places(cx);
    let copy = fixture.scratch.0.join("copy.bas");
    fixture.dialogs.answer(copy.clone());
    fixture.choose(cx, "File", "Save As…");
    fixture.with(cx, |window, _| assert!(window.try_find("disk-changed").is_none()));
    fixture.type_first(cx, "Y");
    fixture.press(cx, SAVE);
    assert!(bytes(&copy).starts_with(b"YXPRINT 1"));
    assert_eq!(bytes(&game), b"PRINT 2\n");
}

/// The choices are above the code of the tab in front, so Save All brings the file to the front.
#[gpui_kit::test]
fn save_all_shows_the_file_that_was_not_saved(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    let game = fixture.open_file(cx, "game.bas", "PRINT 1\n");
    fixture.type_first(cx, "X");
    let turn = fixture.open_file(cx, "turn.bm", "SUB T\n");
    fixture.type_first(cx, "Y");
    write_later(&game, "PRINT 2\n");
    fixture.choose(cx, "File", "Save All");
    assert_eq!(fixture.files(cx), "[game.bas*] turn.bm");
    assert!(fixture.label(cx, "disk-changed").contains("game.bas"));
    assert!(bytes(&turn).starts_with(b"Y"));
}

/// Another program's change that cannot be read now is not written over. Windows alone can keep readers out here.
#[cfg(windows)]
#[gpui_kit::test]
fn a_change_that_cannot_be_read_is_not_written_over(cx: &mut TestAppContext) {
    use std::os::windows::fs::OpenOptionsExt as _;
    /// The share mode that lets others write but not read.
    const FILE_SHARE_WRITE: u32 = 2;
    let fixture = Fixture::open(cx);
    let game = fixture.open_file(cx, "game.bas", "PRINT 1\n");
    fixture.type_first(cx, "X");
    write_later(&game, "PRINT 2\n");
    let held = std::fs::File::options()
        .read(true)
        .share_mode(FILE_SHARE_WRITE)
        .open(&game)
        .unwrap();
    fixture.press(cx, SAVE);
    let status = fixture.label(cx, "status");
    assert!(status.contains("game.bas was not saved"), "status: {status}");
    drop(held);
    assert_eq!(bytes(&game), b"PRINT 2\n");
    fixture.press(cx, SAVE);
    assert!(fixture.label(cx, "disk-changed").contains("game.bas"));
}

#[gpui_kit::test]
fn the_text_in_the_editor_can_be_kept(cx: &mut TestAppContext) {
    let (fixture, game) = changed_in_both_places(cx);
    fixture.with(cx, |window, cx| window.click("keep-mine", cx));
    assert_eq!(fixture.files(cx), "[game.bas*]");
    assert!(history_of(&fixture, &game).contains(&b"PRINT 2\n".to_vec()));
    fixture.press(cx, SAVE);
    assert!(bytes(&game).starts_with(b"XPRINT 1"));
    assert_eq!(fixture.files(cx), "[game.bas]");
}

#[gpui_kit::test]
fn the_file_on_disk_can_be_loaded(cx: &mut TestAppContext) {
    let (fixture, game) = changed_in_both_places(cx);
    fixture.with(cx, |window, cx| window.click("load-disk", cx));
    assert_eq!(fixture.code(cx), "PRINT 2\n");
    assert_eq!(fixture.files(cx), "[game.bas]");
    let mine = history_of(&fixture, &game);
    assert!(mine.iter().any(|v| v.starts_with(b"XPRINT 1")), "{mine:?}");
}

#[gpui_kit::test]
fn the_two_texts_can_be_compared(cx: &mut TestAppContext) {
    let (fixture, _) = changed_in_both_places(cx);
    fixture.with(cx, |window, cx| window.click("compare-disk", cx));
    cx.run_until_parked();
    assert_eq!(fixture.label(cx, "help-panel"), "History");
    fixture.with(cx, |window, _| {
        for id in ["keep-mine", "load-disk", "compare-disk"] {
            assert!(window.find(id).visible(), "{id} is shown beside the open panel");
        }
    });
    let shown = difference(&fixture, cx);
    assert!(shown.contains("PRINT 2") && shown.contains("XPRINT 1"), "{shown}");
}

#[gpui_kit::test]
fn a_file_deleted_elsewhere_stays_open(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    let game = fixture.open_file(cx, "game.bas", "PRINT 1\n");
    std::fs::remove_file(&game).unwrap();
    come_back(&fixture, cx);
    assert_eq!(fixture.files(cx), "[game.bas*]");
    fixture.press(cx, SAVE);
    assert_eq!(bytes(&game), b"PRINT 1\n");
    assert_eq!(fixture.files(cx), "[game.bas]");
}

// The history.

#[gpui_kit::test]
fn two_saves_give_three_versions(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    let game = fixture.open_file(cx, "game.bas", "PRINT 1\n");
    fixture.choose(cx, "File", "History of This File");
    assert!(fixture.text_in(cx, "versions").contains("No version yet"));
    fixture.type_first(cx, "X");
    fixture.press(cx, SAVE);
    fixture.press(cx, SAVE);
    fixture.type_first(cx, "Y");
    fixture.press(cx, "f5");
    let texts = history_of(&fixture, &game);
    assert_eq!(texts.len(), 3, "{texts:?}");
    assert!(texts[0].starts_with(b"YX") && texts[1].starts_with(b"X"));
    assert_eq!(texts[2], b"PRINT 1\n");
    assert_eq!(versions(&fixture, cx), 3, "the panel shows them");
}

#[gpui_kit::test]
fn a_version_is_compared_and_restored(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    let game = fixture.open_file(cx, "game.bas", "PRINT 1\nPRINT 2\n");
    fixture.type_first(cx, "' new\n");
    fixture.press(cx, SAVE);
    let saved = bytes(&game);
    fixture.choose(cx, "File", "History of This File");
    fixture.with(cx, |window, cx| window.click(("version", 1usize), cx));
    cx.run_until_parked();
    let shown = difference(&fixture, cx);
    assert!(shown.contains("' new"), "{shown}");
    fixture.with(cx, |window, cx| window.click("restore", cx));
    cx.run_until_parked();
    assert_eq!(fixture.code(cx), "PRINT 1\nPRINT 2\n");
    assert_eq!(fixture.files(cx), "[game.bas*]");
    assert_eq!(bytes(&game), saved, "Restore writes no file");
    fixture.choose(cx, "Edit", "Undo");
    assert_eq!(fixture.code(cx), "' new\nPRINT 1\nPRINT 2\n");
    assert_eq!(fixture.files(cx), "[game.bas]");
}

/// A line that was deleted since the version is shown as only in it.
#[gpui_kit::test]
fn a_deleted_line_is_shown(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    fixture.open_file(cx, "game.bas", "PRINT 1\nPRINT 2\n");
    fixture.type_first(cx, "' old\n");
    fixture.press(cx, SAVE);
    fixture.choose(cx, "Edit", "Undo");
    fixture.choose(cx, "File", "History of This File");
    fixture.with(cx, |window, cx| window.click(("version", 0usize), cx));
    cx.run_until_parked();
    assert!(difference(&fixture, cx).contains("' old"));
}

#[gpui_kit::test]
fn a_history_that_fails_does_not_stop_a_save(cx: &mut TestAppContext) {
    let scratch = Scratch::new();
    std::fs::create_dir_all(scratch.0.join("data")).unwrap();
    std::fs::write(scratch.0.join("data").join("history"), b"a file in the folder's place").unwrap();
    let fixture = Fixture::open_in(cx, scratch, None);
    let game = fixture.open_file(cx, "game.bas", "PRINT 1\n");
    fixture.type_first(cx, "X");
    fixture.press(cx, SAVE);
    assert!(bytes(&game).starts_with(b"X"));
    let status = fixture.label(cx, "status");
    assert!(status.contains("no version of it was kept"), "status: {status}");
}

#[gpui_kit::test]
fn the_history_can_be_off_and_a_wrong_setting_is_named(cx: &mut TestAppContext) {
    let scratch = Scratch::new();
    std::fs::create_dir_all(scratch.0.join("data")).unwrap();
    let settings = r#"{ "history": { "every_version_days": 0, "days": 0, "versions": "many" } }"#;
    std::fs::write(scratch.0.join("data").join("settings.json"), settings).unwrap();
    let fixture = Fixture::open_in(cx, scratch, None);
    let status = fixture.label(cx, "status");
    assert!(status.contains("`versions`"), "status: {status}");
    let game = fixture.open_file(cx, "game.bas", "PRINT 1\n");
    fixture.type_first(cx, "X");
    fixture.press(cx, SAVE);
    assert!(history_of(&fixture, &game).is_empty());
    fixture.choose(cx, "File", "History of This File");
    assert!(fixture.text_in(cx, "versions").contains("turned off"));
}

/// F1 puts Help in the place of History, whose tab still has the list.
#[gpui_kit::test]
fn help_and_history_share_the_right_panel(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    fixture.open_file(cx, "game.bas", "PRINT 1\n");
    fixture.type_first(cx, "X");
    fixture.press(cx, SAVE);
    fixture.choose(cx, "File", "History of This File");
    assert_eq!(versions(&fixture, cx), 2);
    fixture.click_code(cx);
    fixture.press(cx, "f1");
    assert_eq!(versions(&fixture, cx), 0, "Help is in front");
    assert_eq!(fixture.label(cx, "help-panel"), "Help");
    fixture.with(cx, |window, cx| {
        window.within("right-tabs").within("tabs-inner").click(1usize, cx)
    });
    cx.run_until_parked();
    assert_eq!(versions(&fixture, cx), 2, "the list is still there");
}

// Encodings.

#[gpui_kit::test]
fn an_old_program_is_shown_and_saved_in_its_encoding(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    let old = [b'\'', 0xC9, 0xCD, 0xBB, b'\r', b'\n'];
    let path = fixture.open_file(cx, "old.bas", old);
    assert_eq!(fixture.code(cx), "'╔═╗\n");
    assert_eq!(fixture.label(cx, "encoding"), "Code page 437");
    fixture.type_first(cx, "' é\n");
    fixture.press(cx, SAVE);
    assert_eq!(bytes(&path), [&b"' \x82\r\n"[..], &old].concat());
}

#[gpui_kit::test]
fn a_character_that_does_not_fit_stops_the_save(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    let path = fixture.open_file(cx, "old.bas", "PRINT 1\nPRINT 2\nPRINT 3\n");
    fixture.click_code(cx);
    go_to_line(&fixture, cx, "3");
    fixture.with(cx, |window, cx| window.input("日", cx));
    fixture.press(cx, SAVE);
    assert_eq!(bytes(&path), b"PRINT 1\nPRINT 2\nPRINT 3\n");
    let status = fixture.label(cx, "status");
    for part in ["`日`", "line 3", "Convert to UTF-8"] {
        assert!(status.contains(part), "{part} is not in {status}");
    }
    let fixture = fixture.restart(cx);
    assert!(fixture.code(cx).contains('日'), "it is kept as other unsaved text is");
}

/// A project's encoding decides for a file that holds only ASCII.
#[gpui_kit::test]
fn a_declared_file_gets_its_accent_in_utf_8(cx: &mut TestAppContext) {
    let (fixture, server) = open_with_server(cx);
    server.answer("qb64rust/declaredEncoding", declared("utf8", Some("settings")));
    let main = fixture.open_file(cx, "main.bas", "PRINT 1\n");
    fixture.type_first(cx, "'é\n");
    fixture.press(cx, SAVE);
    assert!(bytes(&main).starts_with("'é".as_bytes()));
}

/// The server is told each file's encoding before its text.
#[gpui_kit::test]
fn the_server_knows_the_encoding(cx: &mut TestAppContext) {
    let (fixture, server) = open_with_server(cx);
    let path = fixture.open_file(cx, "main.bas", "PRINT \"é\"\n");
    let told = server.sent("qb64rust/documentEncoding");
    assert_eq!(
        told.last(),
        Some(&json!({ "uri": file_uri(&path), "encoding": "utf8" }))
    );
}

/// The encoding found later, with the file's program, holds for a file that is still ASCII.
#[gpui_kit::test]
fn a_programs_strings_decide_later(cx: &mut TestAppContext) {
    let (fixture, server) = open_with_server(cx);
    server.answer("qb64rust/declaredEncoding", declared("cp437", None));
    let greet = fixture.open_file(cx, "greet.bm", "SUB Greet\nEND SUB\n");
    assert_eq!(fixture.label(cx, "encoding"), "Code page 437");
    server.answer("qb64rust/declaredEncoding", declared("utf8", Some("settings")));
    send_program(cx, &server, &greet, Some(&fixture.scratch.0.join("main.bas")));
    assert_eq!(fixture.label(cx, "encoding"), "UTF-8");
    assert_eq!(fixture.files(cx), "[greet.bm]", "it is not a change of the file");
}

#[gpui_kit::test]
fn a_file_can_be_read_again_in_the_other_encoding(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    // Two boxes of code page 437 that are valid UTF-8 by chance.
    let path = fixture.open_file(cx, "box.bas", [0xDA, 0xBF]);
    assert_eq!(fixture.code(cx), "\u{6bf}");
    encoding(&fixture, cx, crate::menus::ReadAsCp437);
    assert_eq!(fixture.code(cx), "┌┐");
    assert_eq!(fixture.files(cx), "[box.bas]", "it is not marked unsaved");
    fixture.type_first(cx, "X");
    encoding(&fixture, cx, crate::menus::ReadAsUtf8);
    assert_eq!(fixture.code(cx), "X┌┐", "with unsaved changes it is not read again");
    fixture.press(cx, SAVE);
    assert_eq!(bytes(&path), [b'X', 0xDA, 0xBF]);
}

#[gpui_kit::test]
fn a_file_is_converted_to_utf_8_and_undo_takes_it_back(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    let path = fixture.open_file(cx, "old.bas", [b'\'', 0xC9, 0xCD, 0xBB, b'\n']);
    encoding(&fixture, cx, crate::menus::ConvertToUtf8);
    assert_eq!(fixture.code(cx), "'$ENCODING:UTF8\n'╔═╗\n");
    assert_eq!(fixture.label(cx, "encoding"), "UTF-8");
    fixture.choose(cx, "Edit", "Undo");
    assert_eq!(fixture.code(cx), "'╔═╗\n");
    assert_eq!(fixture.label(cx, "encoding"), "Code page 437");
    assert_eq!(fixture.files(cx), "[old.bas]");
    fixture.choose(cx, "Edit", "Redo");
    assert_eq!(fixture.label(cx, "encoding"), "UTF-8");
    fixture.press(cx, SAVE);
    assert_eq!(bytes(&path), "'$ENCODING:UTF8\n'╔═╗\n".as_bytes());
}

/// A file that declared code page 437 is read as UTF-8 when it changes on disk after its conversion.
#[gpui_kit::test]
fn a_converted_file_changed_elsewhere_keeps_its_encoding(cx: &mut TestAppContext) {
    let (fixture, server) = open_with_server(cx);
    server.answer("qb64rust/declaredEncoding", declared("cp437", Some("line")));
    let game = fixture.open_file(cx, "game.bas", b"'$ENCODING:CP437\nPRINT \"\x82\"\n");
    encoding(&fixture, cx, crate::menus::ConvertToUtf8);
    fixture.press(cx, SAVE);
    let saved = String::from_utf8(bytes(&game)).unwrap();
    write_later(&game, format!("{saved}PRINT 2\n"));
    come_back(&fixture, cx);
    assert_eq!(fixture.code(cx), "'$ENCODING:UTF8\nPRINT \"é\"\nPRINT 2\n");
}

#[gpui_kit::test]
fn a_projects_file_is_converted_with_no_line(cx: &mut TestAppContext) {
    let (fixture, server) = open_with_server(cx);
    server.answer("qb64rust/declaredEncoding", declared("utf8", Some("settings")));
    let path = fixture.open_file(cx, "old.bas", [b'\'', 0xC9, b'\n']);
    assert_eq!(fixture.label(cx, "encoding"), "Code page 437", "it is not valid UTF-8");
    encoding(&fixture, cx, crate::menus::ConvertToUtf8);
    assert_eq!(fixture.code(cx), "'╔\n");
    assert_eq!(fixture.files(cx), "[old.bas*]");
    fixture.press(cx, SAVE);
    assert_eq!(bytes(&path), "'╔\n".as_bytes());
}

#[gpui_kit::test]
fn a_conversion_that_would_lose_a_character_is_refused(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    fixture.open_file(cx, "new.bas", "PRINT 1\nPRINT 2\n'日\n");
    encoding(&fixture, cx, crate::menus::ConvertToCp437);
    assert_eq!(fixture.files(cx), "[new.bas]");
    assert_eq!(fixture.label(cx, "encoding"), "UTF-8");
    let status = fixture.label(cx, "status");
    assert!(status.contains("`日` on line 3"), "status: {status}");
}

// New programs.

#[gpui_kit::test]
fn a_new_program_declares_utf_8_at_its_first_accent(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    fixture.choose(cx, "File", "New");
    fixture.type_first(cx, "PRINT 1 '");
    assert_eq!(fixture.code(cx), "PRINT 1 '", "ASCII needs no line");
    fixture.with(cx, |window, cx| window.input("é", cx));
    cx.run_until_parked();
    assert_eq!(fixture.code(cx), "$STRINGS:UTF8\nPRINT 1 'é");
    assert_eq!(fixture.cursor(cx), (2, 11), "the cursor is after the é");
    let status = fixture.label(cx, "status");
    assert!(status.contains("$STRINGS:UTF8"), "status: {status}");
    fixture.choose(cx, "Edit", "Undo");
    assert_eq!(fixture.code(cx), "PRINT 1 'é");
    fixture.click_code(cx);
    fixture.with(cx, |window, cx| window.input("é", cx));
    cx.run_until_parked();
    assert_eq!(fixture.code(cx), "PRINT 1 'éé", "the line is added once");
}

#[gpui_kit::test]
fn a_new_include_file_declares_its_encoding(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    fixture.choose(cx, "File", "New");
    fixture.type_first(cx, "' turn ");
    let turn = fixture.scratch.0.join("turn.bm");
    fixture.dialogs.answer(turn.clone());
    fixture.press(cx, SAVE);
    let fixture = fixture.restart(cx);
    fixture.click_code(cx);
    fixture.with(cx, |window, cx| window.input("é", cx));
    cx.run_until_parked();
    assert_eq!(fixture.code(cx), "'$ENCODING:UTF8\n' turn é");
    let fixture = fixture.restart(cx);
    fixture.click_code(cx);
    fixture.with(cx, |window, cx| window.input("é", cx));
    cx.run_until_parked();
    assert_eq!(fixture.code(cx), "'$ENCODING:UTF8\n' turn éé");
    fixture.press(cx, SAVE);
    let written = String::from_utf8(bytes(&turn)).unwrap();
    assert!(written.ends_with("' turn éé"), "{written}");
}

#[gpui_kit::test]
fn a_new_program_takes_the_encoding_its_project_chose(cx: &mut TestAppContext) {
    let (fixture, server) = open_with_server(cx);
    server.answer("qb64rust/declaredEncoding", declared("cp437", None));
    fixture.choose(cx, "File", "New");
    fixture.type_first(cx, "'é");
    assert_eq!(fixture.code(cx), "$STRINGS:UTF8\n'é");
    server.answer("qb64rust/declaredEncoding", declared("cp437", Some("settings")));
    let path = fixture.scratch.0.join("new.bas");
    fixture.dialogs.answer(path.clone());
    fixture.press(cx, SAVE);
    assert_eq!(fixture.label(cx, "encoding"), "Code page 437");
    assert!(bytes(&path).ends_with(&[b'\'', 0x82]));
}
