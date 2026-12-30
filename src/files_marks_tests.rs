//! Tests of the box Find a File and of the marks in the tree: errors, Git's changes and the program that Run starts. They
//! follow the scenarios of the OpenSpec change `window-and-files`, group 3.

use std::path::Path;
use std::sync::Arc;

use gpui_kit::TestAppContext;
use gpui_kit::test::TestWindowExt;
use serde_json::json;

use crate::files_panel_tests::{click, come_back, has, open_file, open_program, rows, type_text, write_program};
use crate::git_state::tests::{commit_all, git};
use crate::lsp_client::{StandIn, file_uri};
use crate::window_tests::{Fixture, SAVE, Scratch};

/// Ctrl+P, or Cmd+P on macOS.
const FIND: &str = if cfg!(target_os = "macos") { "cmd-p" } else { "ctrl-p" };

/// Opens the box and types in it.
fn find(fixture: &Fixture, cx: &mut TestAppContext, text: &str) {
    fixture.press(cx, FIND);
    type_text(fixture, cx, text);
}

/// The files found, with `/`.
fn found(fixture: &Fixture, cx: &mut TestAppContext) -> Vec<String> {
    cx.run_until_parked();
    fixture.with(cx, |window, _| {
        let names = window.within("found-names");
        (0usize..)
            .map_while(|ix| names.try_find(("name", ix)))
            .map(|row| row.label().unwrap_or_default().replace('\\', "/"))
            .collect()
    })
}

/// What stands at the right of the row that says this; empty without a mark.
fn marks(fixture: &Fixture, cx: &mut TestAppContext, says: &str) -> String {
    let rows = rows(fixture, cx);
    let row = rows.iter().position(|row| row.trim_end_matches(", in front") == says);
    let row = row.unwrap_or_else(|| panic!("no row {says} in {rows:?}"));
    fixture.with(cx, |window, _| {
        let found = window.within("files").try_find(("marks", row));
        found
            .and_then(|marks| marks.label().map(str::to_string))
            .unwrap_or_default()
    })
}

/// Opens the window with the program of several folders, `cws.bas` in front and the folder `commands` open.
fn open(cx: &mut TestAppContext) -> Fixture {
    let fixture = open_program(cx);
    open_file(&fixture, cx, "cws/cws.bas");
    click(&fixture, cx, "commands");
    fixture
}

/// [`open`] with a stand-in for the server.
fn open_served(cx: &mut TestAppContext) -> (Fixture, Arc<StandIn>) {
    let scratch = Scratch::new();
    write_program(&scratch.0);
    let (client, server) = StandIn::client();
    let fixture = Fixture::open_in(cx, scratch, Some(client));
    open_file(&fixture, cx, "cws/cws.bas");
    click(&fixture, cx, "commands");
    (fixture, server)
}

/// The server's report of so many errors in a file.
fn report(cx: &mut TestAppContext, server: &StandIn, file: &Path, errors: usize) {
    let place = json!({ "line": 0, "character": 0 });
    let error = json!({ "range": { "start": place, "end": place }, "severity": 1, "message": "a `)` is missing" });
    let params = json!({ "uri": file_uri(file), "diagnostics": vec![error; errors] });
    server.notify("textDocument/publishDiagnostics", params);
    cx.run_until_parked();
}

/// Writes the program of several folders, commits all of it, and opens the window as [`open`] does.
fn open_repository(cx: &mut TestAppContext) -> Fixture {
    let scratch = Scratch::new();
    write_program(&scratch.0);
    // What is there is no repository.
    std::fs::remove_dir_all(scratch.0.join("cws/.git")).unwrap();
    commit_all(&scratch.0.join("cws"));
    let fixture = Fixture::open_in(cx, scratch, None);
    open_file(&fixture, cx, "cws/cws.bas");
    click(&fixture, cx, "commands");
    fixture
}

// The box.

#[gpui_kit::test]
fn a_part_of_a_name_opens_the_file(cx: &mut TestAppContext) {
    let fixture = open(cx);
    find(&fixture, cx, "NAV");
    assert_eq!(found(&fixture, cx), ["commands/navy.bm"]);
    fixture.press(cx, "enter");
    assert_eq!(fixture.files(cx), "cws.bas [navy.bm]");
    type_text(&fixture, cx, "x");
    assert_eq!(fixture.code(cx), "xSUB navy\nEND SUB\n");
    assert!(
        !has(&fixture, cx, "found-names"),
        "the box is empty, and the tree is back"
    );
    assert!(has(&fixture, cx, "files"));
}

#[gpui_kit::test]
fn a_folder_and_a_name_find_a_file(cx: &mut TestAppContext) {
    let fixture = open(cx);
    find(&fixture, cx, "tests rules");
    assert_eq!(found(&fixture, cx), ["tests/rules_test.bas"]);
}

#[gpui_kit::test]
fn the_arrows_choose_one_of_the_files_found(cx: &mut TestAppContext) {
    let fixture = open(cx);
    find(&fixture, cx, "bm");
    assert_eq!(
        found(&fixture, cx),
        ["commands/army.bm", "commands/navy.bm", "draw/map.bm"]
    );
    for key in ["down", "down", "down", "up", "enter"] {
        fixture.press(cx, key);
    }
    assert_eq!(fixture.files(cx), "cws.bas [navy.bm]");
}

#[gpui_kit::test]
fn a_click_opens_a_file_that_was_found(cx: &mut TestAppContext) {
    let fixture = open(cx);
    find(&fixture, cx, "bm");
    fixture.with(cx, |window, cx| {
        window.within("found-names").click(("name", 2usize), cx)
    });
    cx.run_until_parked();
    assert_eq!(fixture.files(cx), "cws.bas [map.bm]");
}

#[gpui_kit::test]
fn nothing_found_is_said_in_place_of_the_tree(cx: &mut TestAppContext) {
    let fixture = open(cx);
    find(&fixture, cx, "zebra");
    let note = fixture.label(cx, "names-note");
    assert!(note.starts_with("No file has this"), "{note}");
    assert!(!has(&fixture, cx, "files"));
    fixture.press(cx, "enter");
    assert_eq!(fixture.files(cx), "[cws.bas]");
}

#[gpui_kit::test]
fn esc_brings_the_tree_back_and_the_keys_to_the_code(cx: &mut TestAppContext) {
    let fixture = open(cx);
    let before = rows(&fixture, cx);
    find(&fixture, cx, "navy");
    fixture.press(cx, "escape");
    assert_eq!(rows(&fixture, cx), before);
    type_text(&fixture, cx, "x");
    assert_eq!(fixture.files(cx), "[cws.bas*]");
    // Emptying the box by hand brings it back too, with the keys in the box.
    find(&fixture, cx, "n");
    fixture.press(cx, "backspace");
    assert!(has(&fixture, cx, "files"));
    // So does the key of the Files view.
    type_text(&fixture, cx, "navy");
    assert!(!has(&fixture, cx, "files"));
    fixture.press(
        cx,
        if cfg!(target_os = "macos") {
            "cmd-shift-e"
        } else {
            "ctrl-shift-e"
        },
    );
    assert!(has(&fixture, cx, "files"));
}

#[gpui_kit::test]
fn what_a_gitignore_names_is_not_found(cx: &mut TestAppContext) {
    let fixture = open(cx);
    fixture.write("cws/.gitignore", "tests/out/\n");
    fixture.write("cws/tests/out/cws.bas", "\n");
    find(&fixture, cx, "cws.bas");
    assert_eq!(found(&fixture, cx), ["cws.bas"]);
}

#[gpui_kit::test]
fn a_hundred_files_are_listed_and_more_are_said(cx: &mut TestAppContext) {
    let fixture = open(cx);
    for n in 0..120 {
        fixture.write(&format!("cws/maps/part{n:03}.txt"), "\n");
    }
    find(&fixture, cx, "part");
    let note = fixture.label(cx, "names-note");
    assert!(note.starts_with("The first 100 of 120 files."), "{note}");
    // The last one that is listed is the last one the arrows reach.
    for _ in 0..110 {
        fixture.press(cx, "down");
    }
    fixture.press(cx, "enter");
    assert_eq!(fixture.files(cx), "cws.bas [part099.txt]");
}

// Errors.

#[gpui_kit::test]
fn an_error_marks_a_closed_file_and_its_folders(cx: &mut TestAppContext) {
    let (fixture, server) = open_served(cx);
    let army = fixture.scratch.0.join("cws/commands/army.bm");
    report(cx, &server, &army, 1);
    assert_eq!(marks(&fixture, cx, "army.bm"), "1");
    assert_eq!(marks(&fixture, cx, "commands"), "●");
    assert_eq!(marks(&fixture, cx, "navy.bm"), "");
    assert_eq!(marks(&fixture, cx, "draw"), "");
    report(cx, &server, &army, 0);
    assert_eq!(marks(&fixture, cx, "army.bm"), "");
    assert_eq!(marks(&fixture, cx, "commands"), "");
}

// The program that Run starts.

#[gpui_kit::test]
fn the_program_that_run_starts_is_marked(cx: &mut TestAppContext) {
    let (fixture, server) = open_served(cx);
    assert_eq!(marks(&fixture, cx, "cws.bas"), "▷");
    click(&fixture, cx, "army.bm");
    let army = fixture.scratch.0.join("cws/commands/army.bm");
    let cws = fixture.scratch.0.join("cws/cws.bas");
    let program = json!({ "uri": file_uri(&army), "program": file_uri(&cws), "source": "open" });
    server.notify("qb64rust/program", program);
    cx.run_until_parked();
    assert_eq!(marks(&fixture, cx, "cws.bas"), "▷");
    assert_eq!(marks(&fixture, cx, "army.bm"), "");
    let row = rows(&fixture, cx).iter().position(|row| row == "cws.bas").unwrap();
    let says = fixture.with(cx, |window, _| {
        let runs = window.within("files").find(("runs", row));
        runs.label().map(str::to_string)
    });
    assert_eq!(says.as_deref(), Some("Run starts this program"));
    // A program of its own.
    click(&fixture, cx, "tests");
    click(&fixture, cx, "rules_test.bas");
    assert_eq!(marks(&fixture, cx, "rules_test.bas"), "▷");
    assert_eq!(marks(&fixture, cx, "cws.bas"), "");
    // F5 would build nothing for a text.
    click(&fixture, cx, "navy.bm");
    assert_eq!(marks(&fixture, cx, "rules_test.bas"), "");
}

// Collapse All.

#[gpui_kit::test]
fn all_folders_close_at_once(cx: &mut TestAppContext) {
    let fixture = open(cx);
    click(&fixture, cx, "draw");
    fixture.with(cx, |window, cx| window.click("collapse-all", cx));
    cx.run_until_parked();
    assert_eq!(
        rows(&fixture, cx),
        ["commands", "draw", "tests", "cws.bas, in front", "title.png"]
    );
}

// Git.

#[gpui_kit::test]
fn changes_since_the_last_commit_are_marked(cx: &mut TestAppContext) {
    let fixture = open_repository(cx);
    assert_eq!(fixture.label(cx, "branch"), "main");
    for name in ["cws.bas", "army.bm", "commands"] {
        assert_eq!(marks(&fixture, cx, name).replace('▷', ""), "", "{name}");
    }
    // A save, and what another program does.
    fixture.type_first(cx, "' ");
    fixture.press(cx, SAVE);
    assert_eq!(marks(&fixture, cx, "cws.bas"), "M ▷");
    fixture.write("cws/commands/army.bm", "SUB army\nx = 1\nEND SUB\n");
    fixture.write("cws/notes.txt", "\n");
    come_back(&fixture, cx);
    assert_eq!(marks(&fixture, cx, "army.bm"), "M");
    assert_eq!(marks(&fixture, cx, "commands"), "●");
    assert_eq!(marks(&fixture, cx, "notes.txt"), "U");
    // A commit made elsewhere, on another branch.
    let cws = fixture.scratch.0.join("cws");
    git(&cws, &["checkout", "--quiet", "-b", "trial"]);
    commit_all(&cws);
    come_back(&fixture, cx);
    assert_eq!(marks(&fixture, cx, "cws.bas"), "▷");
    assert_eq!(marks(&fixture, cx, "commands"), "");
    assert_eq!(marks(&fixture, cx, "notes.txt"), "");
    assert_eq!(fixture.label(cx, "branch"), "trial");
}

#[gpui_kit::test]
fn errors_stand_before_a_change(cx: &mut TestAppContext) {
    let scratch = Scratch::new();
    write_program(&scratch.0);
    std::fs::remove_dir_all(scratch.0.join("cws/.git")).unwrap();
    commit_all(&scratch.0.join("cws"));
    let (client, server) = StandIn::client();
    let fixture = Fixture::open_in(cx, scratch, Some(client));
    let army = fixture.write("cws/commands/army.bm", "SUB army\nx = (1\nEND SUB\n");
    open_file(&fixture, cx, "cws/cws.bas");
    click(&fixture, cx, "commands");
    report(cx, &server, &army, 2);
    assert_eq!(marks(&fixture, cx, "army.bm"), "2, M");
    report(cx, &server, &army, 0);
    assert_eq!(marks(&fixture, cx, "army.bm"), "M");
}

#[gpui_kit::test]
fn the_branch_is_shown_while_the_panel_is_closed(cx: &mut TestAppContext) {
    let fixture = open_repository(cx);
    fixture.with(cx, |window, cx| window.click("icon-files", cx));
    let fixture = fixture.restart(cx);
    assert!(!has(&fixture, cx, "left-panel"));
    assert_eq!(fixture.label(cx, "branch"), "main");
}

#[gpui_kit::test]
fn without_git_nothing_is_marked_or_said(cx: &mut TestAppContext) {
    let scratch = Scratch::new();
    write_program(&scratch.0);
    std::fs::remove_dir_all(scratch.0.join("cws/.git")).unwrap();
    commit_all(&scratch.0.join("cws"));
    std::fs::write(scratch.0.join("cws/notes.txt"), "\n").unwrap();
    let fixture = Fixture::open_with_git(cx, scratch, "no-such-git");
    open_file(&fixture, cx, "cws/cws.bas");
    assert_eq!(marks(&fixture, cx, "notes.txt"), "");
    assert_eq!(marks(&fixture, cx, "cws.bas"), "▷");
    assert!(!has(&fixture, cx, "branch"));
    let status = fixture.label(cx, "status");
    assert!(!status.to_lowercase().contains("git"), "{status}");
}
