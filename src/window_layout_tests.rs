//! Tests of the window's parts: the column of icons, the Outline, the toolbar that can be hidden, the path above the code
//! and the status line. They follow the scenarios of the OpenSpec change `window-and-files`, group 2.

use std::sync::Arc;

use gpui_kit::test::TestWindowExt;
use gpui_kit::{Action, TestAppContext};
use serde_json::{Value, json};

use crate::debugging_tests::Game;
use crate::lsp_client::{StandIn, file_uri};
use crate::menus::{FindInFiles, ShowDebug, ShowFiles, ShowHelp};
use crate::running_tests::echoing_compiler;
use crate::window_tests::{Fixture, SAVE};

/// Ctrl, or Cmd on macOS, with a key.
fn ctrl(key: &str) -> String {
    let modifier = if cfg!(target_os = "macos") { "cmd" } else { "ctrl" };
    format!("{modifier}-{key}")
}

/// Whether an element is drawn.
fn shown(fixture: &Fixture, cx: &mut TestAppContext, id: &'static str) -> bool {
    fixture.with(cx, |window, _| window.try_find(id).is_some())
}

/// Clicks an element.
fn click(fixture: &Fixture, cx: &mut TestAppContext, id: &'static str) {
    fixture.with(cx, |window, cx| window.click(id, cx));
    cx.run_until_parked();
}

/// Types where the keys are.
fn type_text(fixture: &Fixture, cx: &mut TestAppContext, text: &str) {
    fixture.with(cx, |window, cx| window.input(text, cx));
    cx.run_until_parked();
}

/// The tooltip of a button, which a screen reader reads as its description.
fn tooltip(fixture: &Fixture, cx: &mut TestAppContext, id: &'static str) -> String {
    fixture.with(cx, |window, _| {
        window.find(id).description().unwrap_or_default().to_string()
    })
}

/// Whether the button of a view at the left is marked.
fn marked(fixture: &Fixture, cx: &mut TestAppContext, id: &'static str) -> bool {
    fixture.with(cx, |window, _| window.find(id).selected() == Some(true))
}

/// Opens the window with a stand-in for the server.
fn open_served(cx: &mut TestAppContext) -> (Fixture, Arc<StandIn>) {
    let (client, server) = StandIn::client();
    (Fixture::open_with(cx, Some(client)), server)
}

/// The server's report of what is wrong in a file: the severity, 1 for an error, the line from 0, and the text of each.
fn report(cx: &mut TestAppContext, server: &StandIn, file: &std::path::Path, found: &[(u32, u32, &str)]) {
    let found = found.iter().map(|(severity, line, message)| {
        json!({
            "range": { "start": { "line": line, "character": 2 }, "end": { "line": line, "character": 3 } },
            "severity": severity,
            "message": message,
        })
    });
    let params = json!({ "uri": file_uri(file), "diagnostics": found.collect::<Vec<_>>() });
    server.notify("textDocument/publishDiagnostics", params);
    cx.run_until_parked();
}

// The icons.

#[gpui_kit::test]
fn the_search_icon_shows_the_results_again(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    fixture.open_file(cx, "game.bas", "supply = 1\n");
    assert!(marked(&fixture, cx, "icon-files") && !marked(&fixture, cx, "icon-search"));
    fixture.press(cx, &ctrl("shift-f"));
    type_text(&fixture, cx, "supply");
    fixture.press(cx, "enter");
    let title = fixture.label(cx, "find-title");
    assert!(title.contains("1 match"), "{title}");
    fixture.press(cx, &ctrl("shift-e"));
    assert_eq!(fixture.label(cx, "left-panel"), "Files");
    click(&fixture, cx, "icon-search");
    assert_eq!(fixture.label(cx, "left-panel"), "Search");
    assert!(!marked(&fixture, cx, "icon-files") && marked(&fixture, cx, "icon-search"));
    assert_eq!(fixture.label(cx, "find-title"), title);
}

#[gpui_kit::test]
fn the_icon_of_the_view_shown_closes_the_panel(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    fixture.write("game/rules/army.bm", "\n");
    fixture.open_file(cx, "game/game.bas", "PRINT 1\n");
    cx.run_until_parked();
    let rows = |cx: &mut TestAppContext| {
        fixture.with(cx, |window, _| {
            let files = window.within("files");
            (0usize..).map_while(|ix| files.try_find(("file", ix))).count()
        })
    };
    fixture.with(cx, |window, cx| window.within("files").click(("file", 0usize), cx));
    cx.run_until_parked();
    assert_eq!(rows(cx), 3);
    click(&fixture, cx, "icon-files");
    assert!(!shown(&fixture, cx, "left-panel"));
    assert!(shown(&fixture, cx, "icon-files"), "the icons stay");
    click(&fixture, cx, "icon-files");
    assert_eq!(fixture.label(cx, "left-panel"), "Files");
    assert_eq!(rows(cx), 3, "the same folder is open");
}

#[gpui_kit::test]
fn the_icons_at_the_foot_open_help_and_settings(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    click(&fixture, cx, "icon-help");
    assert_eq!(fixture.label(cx, "help-panel"), "Help");
    assert_eq!(fixture.label(cx, "left-panel"), "Files");
    click(&fixture, cx, "icon-settings");
    assert_eq!(fixture.label(cx, "help-panel"), "Settings");
}

#[gpui_kit::test]
fn an_icon_shows_its_name_and_its_key(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    for (id, name, action) in [
        ("icon-files", "Files", Box::new(ShowFiles) as Box<dyn Action>),
        ("icon-search", "Search", Box::new(FindInFiles)),
        ("icon-debug", "Run and Debug", Box::new(ShowDebug)),
        ("icon-help", "Help", Box::new(ShowHelp)),
    ] {
        assert_eq!(tooltip(&fixture, cx, id), name);
        // The tooltip takes the key from the key bindings.
        let keys = fixture.with(cx, |window, _| window.bindings_for_action(action.as_ref()).len());
        assert!(keys > 0, "{name} has a key");
    }
}

#[gpui_kit::test]
fn the_files_icon_counts_the_unsaved_files(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    for name in ["a.bas", "b.bas"] {
        fixture.open_file(cx, name, "PRINT 1\n");
        assert_eq!(fixture.label(cx, "icon-files").contains("unsaved"), name == "b.bas");
        fixture.type_first(cx, "x");
    }
    assert_eq!(fixture.label(cx, "icon-files"), "Files, 2 unsaved");
    fixture.choose(cx, "File", "Save All");
    assert_eq!(fixture.label(cx, "icon-files"), "Files");
}

// The Outline.

#[gpui_kit::test]
fn the_heading_opens_the_outline_and_leaves_the_keys(cx: &mut TestAppContext) {
    let (fixture, server) = open_served(cx);
    let game = fixture.open_file(cx, "game.bas", "SUB greet\nEND SUB\n");
    let range = json!({ "start": { "line": 0, "character": 4 }, "end": { "line": 0, "character": 9 } });
    let place = json!({ "uri": file_uri(&game), "range": range });
    server.answer(
        "workspace/symbol",
        json!([{ "name": "greet", "kind": 6, "location": place }]),
    );
    fixture.click_code(cx);
    assert!(!shown(&fixture, cx, "outline"));
    click(&fixture, cx, "outline-heading");
    let sub = fixture.with(cx, |window, _| window.find(("sub", 1usize)).label().map(str::to_string));
    assert_eq!(sub.as_deref(), Some("SUB greet"));
    type_text(&fixture, cx, "'");
    assert!(fixture.code(cx).contains('\''), "the keys are in the code");
    // The tree has room above it.
    let (tree, outline) = fixture.with(cx, |window, _| {
        (window.find("files").bounds(), window.find("outline").bounds())
    });
    assert!(tree.size.height > gpui_kit::px(100.) && tree.bottom() <= outline.top() + gpui_kit::px(1.));
    assert!(outline.size.height > gpui_kit::px(100.));
    fixture.press(cx, SAVE);
    let fixture = fixture.restart(cx);
    assert!(shown(&fixture, cx, "outline") && shown(&fixture, cx, "files"));
    click(&fixture, cx, "outline-heading");
    let fixture = fixture.restart(cx);
    assert!(!shown(&fixture, cx, "outline"));
}

// The toolbar.

#[gpui_kit::test]
fn a_hidden_toolbar_leaves_run_at_the_tabs(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    fixture.open_file(cx, "game.bas", "PRINT 1\n");
    fixture.choose(cx, "View", "Toolbar");
    assert!(!shown(&fixture, cx, "toolbar") && !shown(&fixture, cx, "new"));
    let (row, run) = fixture.with(cx, |window, _| {
        (window.find("tab-row").bounds(), window.find("run").bounds())
    });
    assert!(
        run.top() >= row.top() && run.bottom() <= row.bottom(),
        "{run:?} in {row:?}"
    );
    assert!(row.right() - run.right() < gpui_kit::px(30.), "it is at the right");
    let fixture = fixture.restart(cx);
    assert!(!shown(&fixture, cx, "toolbar") && shown(&fixture, cx, "run"));
    fixture.choose(cx, "View", "Toolbar");
    assert!(shown(&fixture, cx, "toolbar"));
}

#[gpui_kit::test]
fn a_right_click_on_the_toolbar_hides_it(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    fixture.with(cx, |window, cx| window.right_click("toolbar", cx));
    cx.run_until_parked();
    assert_eq!(fixture.menu_items(cx), ["Hide the Toolbar"]);
    fixture.with(cx, |window, cx| window.within("popup-menu").click(0usize, cx));
    cx.run_until_parked();
    assert!(!shown(&fixture, cx, "toolbar"));
}

#[gpui_kit::test]
fn the_form_hides_the_toolbar(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    fixture.choose(cx, "File", "Settings…");
    click(&fixture, cx, "set-toolbar");
    assert!(!shown(&fixture, cx, "toolbar"));
}

#[gpui_kit::test]
fn the_buttons_of_a_stop_are_at_the_tabs_too(cx: &mut TestAppContext) {
    let game = Game::open(cx);
    game.fixture.choose(cx, "View", "Toolbar");
    game.start(cx);
    game.stop(cx, 4);
    let row = game.fixture.with(cx, |window, _| window.find("tab-row").bounds());
    for id in ["continue", "step", "into", "out", "stop"] {
        let button = game.fixture.with(cx, |window, _| window.find(id).bounds());
        assert!(button.bottom() <= row.bottom() && button.top() >= row.top(), "{id}");
        assert!(button.right() <= row.right(), "{id}");
    }
    assert!(!shown(&game.fixture, cx, "run"));
}

#[gpui_kit::test]
fn run_says_what_it_builds_while_the_toolbar_is_hidden(cx: &mut TestAppContext) {
    let (fixture, server) = open_served(cx);
    echoing_compiler(&fixture, cx);
    let game = fixture.open_file(cx, "game.bas", "'$INCLUDE:'turn.bm'\n");
    fixture.choose(cx, "Run", "Command Line…");
    type_text(&fixture, cx, "/level 3");
    fixture.press(cx, "enter");
    let turn = fixture.open_file(cx, "turn.bm", "SUB T\nEND SUB\n");
    let program = json!({ "uri": file_uri(&turn), "program": file_uri(&game), "source": "open" });
    server.notify("qb64rust/program", program);
    cx.run_until_parked();
    fixture.choose(cx, "View", "Toolbar");
    let text = tooltip(&fixture, cx, "run");
    assert!(text.contains("game.bas /level 3"), "{text}");
}

// The path above the code.

/// A file of two SUBs, on lines 2 to 4 and 6 to 7.
const RAILROAD: &str =
    "' rails\nFUNCTION railroad_capacity (n)\n  x = n\nEND FUNCTION\n\nSUB lay_track\nEND SUB\n' end\n";

/// What the server says of it. The TYPE is no section.
fn sections() -> Value {
    let symbol = |name: &str, kind: u32, from: u32, to: u32| {
        let whole = json!({ "start": { "line": from, "character": 0 }, "end": { "line": to, "character": 3 } });
        json!({ "name": name, "kind": kind, "range": whole, "selectionRange": whole })
    };
    json!([
        symbol("railroad_capacity", 12, 1, 3),
        symbol("lay_track", 6, 5, 6),
        symbol("rail", 23, 7, 7),
    ])
}

#[gpui_kit::test]
fn the_path_follows_the_cursor_without_asking(cx: &mut TestAppContext) {
    let (fixture, server) = open_served(cx);
    server.answer("textDocument/documentSymbol", sections());
    fixture.write("cws/cws.bas", "'$INCLUDE:'rules/railroad.bm'\n");
    fixture.dialogs.answer(fixture.scratch.0.join("cws"));
    fixture.choose(cx, "File", "Open Folder…");
    let file = fixture.open_file(cx, "cws/rules/railroad.bm", RAILROAD);
    assert_eq!(fixture.label(cx, "code-path"), "rules › railroad.bm");
    report(cx, &server, &file, &[]);
    fixture.click_code(cx);
    fixture.press(cx, &ctrl("home"));
    let asked = server.sent("textDocument/documentSymbol").len();
    assert_eq!(asked, 1);
    for path in [
        "rules › railroad.bm › railroad_capacity",
        "rules › railroad.bm › railroad_capacity",
        "rules › railroad.bm › railroad_capacity",
        "rules › railroad.bm",
        "rules › railroad.bm › lay_track",
        "rules › railroad.bm › lay_track",
        "rules › railroad.bm",
    ] {
        fixture.press(cx, "down");
        assert_eq!(fixture.label(cx, "code-path"), path, "line {}", fixture.cursor(cx).0);
    }
    assert_eq!(server.sent("textDocument/documentSymbol").len(), asked);
    // The name of the SUB goes to its first line.
    fixture.press(cx, "up");
    click(&fixture, cx, "path-sub");
    assert_eq!(fixture.cursor(cx), (6, 1));
}

#[gpui_kit::test]
fn a_part_of_the_path_shows_its_row(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    fixture.write("cws/a.txt", "\n");
    fixture.dialogs.answer(fixture.scratch.0.join("cws"));
    fixture.choose(cx, "File", "Open Folder…");
    fixture.open_file(cx, "cws/rules/railroad.bm", RAILROAD);
    click(&fixture, cx, "icon-files");
    assert!(!shown(&fixture, cx, "left-panel"));
    fixture.with(cx, |window, cx| window.click(("path-part", 0usize), cx));
    cx.run_until_parked();
    fixture.with(cx, |_, _| ());
    cx.run_until_parked();
    let rows = |cx: &mut TestAppContext| {
        fixture.with(cx, |window, _| {
            let files = window.within("files");
            let rows = (0usize..).map_while(|ix| files.try_find(("file", ix)));
            rows.map(|row| row.label().unwrap_or_default().to_string())
                .collect::<Vec<_>>()
        })
    };
    assert_eq!(rows(cx), ["rules", "railroad.bm, in front", "a.txt"]);
    // The folder is chosen, and the keys are in the tree: Enter closes it.
    fixture.press(cx, "enter");
    assert_eq!(rows(cx), ["rules", "a.txt"]);
}

#[gpui_kit::test]
fn a_file_elsewhere_has_the_name_of_its_own_folder(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    assert_eq!(fixture.label(cx, "code-path"), "Untitled");
    fixture.write("cws/cws.bas", "\n");
    fixture.dialogs.answer(fixture.scratch.0.join("cws"));
    fixture.choose(cx, "File", "Open Folder…");
    fixture.open_file(cx, "other/deep/chess.bas", "PRINT 1\n");
    assert_eq!(fixture.label(cx, "code-path"), "deep › chess.bas");
}

// The status line.

#[gpui_kit::test]
fn the_status_line_counts_the_errors_of_closed_files_too(cx: &mut TestAppContext) {
    let (fixture, server) = open_served(cx);
    let turn = fixture.write("turn.bm", "x = 1\ny = (2\n");
    let game = fixture.open_file(cx, "game.bas", "'$INCLUDE:'turn.bm'\n");
    assert_eq!(fixture.label(cx, "problem-count"), "0 errors, 0 warnings");
    report(cx, &server, &game, &[(2, 0, "unused")]);
    report(cx, &server, &turn, &[(1, 1, "expected `)`")]);
    assert_eq!(fixture.label(cx, "problem-count"), "1 error, 1 warning");
    click(&fixture, cx, "problem-count");
    assert_eq!(fixture.files(cx), "game.bas [turn.bm]");
    assert_eq!(fixture.cursor(cx), (2, 3));
    report(cx, &server, &turn, &[]);
    assert_eq!(fixture.label(cx, "problem-count"), "0 errors, 1 warning");
}

#[gpui_kit::test]
fn the_status_line_says_where_the_cursor_is(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    fixture.open_file(cx, "notes.txt", "one\ntwo\nthree\n");
    fixture.click_code(cx);
    fixture.press(cx, &ctrl("home"));
    fixture.press(cx, "down");
    fixture.press(cx, "right");
    assert_eq!(fixture.label(cx, "cursor-place"), "Ln 2, Col 2");
    click(&fixture, cx, "cursor-place");
    assert!(shown(&fixture, cx, "go-to-line"));
}
