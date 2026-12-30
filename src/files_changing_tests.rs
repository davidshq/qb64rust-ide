//! Tests of making, renaming, moving, copying and deleting files in the tree, and of the lines that include them. They
//! follow the scenarios of the OpenSpec change `window-and-files`, groups 4 and 5. Nothing reaches the real Recycle Bin.

use std::path::Path;
use std::sync::Arc;

use gpui_kit::test::TestWindowExt;
use gpui_kit::{ScrollDelta, TestAppContext, point, px};
use serde_json::{Value, json};

use crate::files_panel_tests::{
    choose, click, come_back, double_click, has, open_file, open_folder, place_in_menu, right_click, row, rows,
    show_files, tabs, type_text,
};
use crate::lsp_client::{StandIn, file_uri};
use crate::run_options::{Options, RunOptions};
use crate::setup::LinesAnswer;
use crate::window_tests::{Fixture, SAVE, Scratch};

/// Ctrl, or Cmd on macOS, with a key.
fn ctrl(key: &str) -> String {
    format!("{}-{key}", if cfg!(target_os = "macos") { "cmd" } else { "ctrl" })
}

/// Writes a program whose rules are in a folder.
fn write_rules(folder: &Path) {
    for (name, text) in [
        ("cws.bas", "PRINT 1\n'$INCLUDE: 'rules/army.bm'\n"),
        ("supply.bm", "SUB supply\nEND SUB\n"),
        ("title.png", "\0"),
        (
            "rules/army.bm",
            "SUB army\nPRINT 1\nPRINT 2\nPRINT 3\nPRINT 4\nEND SUB\n",
        ),
        ("rules/battle.bm", "SUB battle\nEND SUB\n"),
        ("rules/deep/city.bm", "SUB city\nEND SUB\n"),
        ("tests/rules_test.bas", "'$INCLUDE: '../rules/army.bm'\nPRINT 2\n"),
    ] {
        let path = folder.join("cws").join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
}

/// Opens the window with that program, `cws.bas` in front, the folder `rules` open and the keys in the tree.
fn open(cx: &mut TestAppContext) -> Fixture {
    let scratch = Scratch::new();
    write_rules(&scratch.0);
    prepare(Fixture::open_in(cx, scratch, None), cx)
}

/// Opens `cws.bas` and the folder `rules` in a new window.
fn prepare(fixture: Fixture, cx: &mut TestAppContext) -> Fixture {
    open_file(&fixture, cx, "cws/cws.bas");
    show_files(&fixture, cx);
    click(&fixture, cx, "rules");
    fixture
}

/// [`open`] with a stand-in for a server that can look for the lines.
fn open_served(cx: &mut TestAppContext) -> (Fixture, Arc<StandIn>) {
    let scratch = Scratch::new();
    write_rules(&scratch.0);
    let able = json!({ "workspace": { "fileOperations": { "willRename": { "filters": [] } } } });
    let (client, server) = StandIn::client_able(able);
    (prepare(Fixture::open_in(cx, scratch, Some(client)), cx), server)
}

/// Whether the program has this file, in this letter case.
fn is_there(fixture: &Fixture, name: &str) -> bool {
    let path = fixture.scratch.0.join("cws").join(name);
    let Ok(entries) = std::fs::read_dir(path.parent().unwrap()) else {
        return false;
    };
    entries
        .flatten()
        .any(|entry| Some(entry.file_name().as_os_str()) == path.file_name())
}

/// What a file of the program holds.
fn text(fixture: &Fixture, name: &str) -> String {
    std::fs::read_to_string(fixture.scratch.0.join("cws").join(name)).unwrap()
}

/// What the status line says.
fn status(fixture: &Fixture, cx: &mut TestAppContext) -> String {
    fixture.label(cx, "status")
}

/// Chooses a row, and types a new name for it over the whole old one.
fn rename(fixture: &Fixture, cx: &mut TestAppContext, row: &str, name: &str) {
    right_click(fixture, cx, row);
    choose(fixture, cx, "Rename");
    fixture.press(cx, &ctrl("a"));
    type_text(fixture, cx, name);
    fixture.press(cx, "enter");
}

/// Cuts or copies a row, and pastes on another.
fn paste(fixture: &Fixture, cx: &mut TestAppContext, how: &str, from: &str, to: &str) {
    right_click(fixture, cx, from);
    choose(fixture, cx, how);
    right_click(fixture, cx, to);
    choose(fixture, cx, "Paste");
}

/// Drags the row that says `from` onto the one that says `to`.
fn drag(fixture: &Fixture, cx: &mut TestAppContext, from: &str, to: &str) {
    let (from, to) = (row(fixture, cx, from), row(fixture, cx, to));
    fixture.with(cx, |window, cx| {
        let mut middle = |ix: usize| window.within("files").find(("file", ix)).bounds().center();
        let (from, to) = (middle(from), middle(to));
        window.drag(from, to, cx);
    });
    cx.run_until_parked();
}

// The box for a name.

#[gpui_kit::test]
fn a_new_file_is_made_in_the_folder_and_opened(cx: &mut TestAppContext) {
    let fixture = open(cx);
    right_click(&fixture, cx, "rules");
    choose(&fixture, cx, "New File");
    assert_eq!(rows(&fixture, cx)[1], "Name of the new file");
    type_text(&fixture, cx, "supply.bm");
    fixture.press(cx, "enter");
    assert_eq!(text(&fixture, "rules/supply.bm"), "");
    assert_eq!(fixture.files(cx), "cws.bas [supply.bm]");
    assert_eq!(tabs(&fixture, cx)[1], "supply.bm", "it stays");
    type_text(&fixture, cx, "x");
    assert_eq!(fixture.code(cx), "x");
    assert!(rows(&fixture, cx).contains(&"supply.bm, in front".to_string()));
}

/// A new file is UTF-8, as a program is that File, New made, and says so once it has a character of its own.
#[gpui_kit::test]
fn a_new_file_is_utf_8(cx: &mut TestAppContext) {
    let fixture = open(cx);
    right_click(&fixture, cx, "cws.bas, in front");
    choose(&fixture, cx, "New File");
    type_text(&fixture, cx, "turn");
    fixture.press(cx, "enter");
    assert!(is_there(&fixture, "turn.bas"));
    type_text(&fixture, cx, "'é");
    fixture.press(cx, SAVE);
    let ending = if cfg!(windows) { "\r\n" } else { "\n" };
    assert_eq!(text(&fixture, "turn.bas"), format!("$STRINGS:UTF8{ending}'é"));
}

#[gpui_kit::test]
fn a_new_folder_is_made_beside_the_chosen_file_and_chosen(cx: &mut TestAppContext) {
    let fixture = open(cx);
    click(&fixture, cx, "cws.bas, in front");
    fixture.with(cx, |window, cx| window.click("new-folder", cx));
    cx.run_until_parked();
    assert_eq!(rows(&fixture, cx)[0], "Name of the new folder");
    type_text(&fixture, cx, "music");
    fixture.press(cx, "enter");
    assert!(fixture.scratch.0.join("cws/music").is_dir());
    // It is chosen, with the keys in the tree: F2 is about it.
    let ix = row(&fixture, cx, "music");
    fixture.press(cx, "f2");
    assert_eq!(rows(&fixture, cx)[ix], "New name of music");
}

#[gpui_kit::test]
fn escape_and_an_empty_name_make_nothing(cx: &mut TestAppContext) {
    let fixture = open(cx);
    let before = rows(&fixture, cx);
    fixture.with(cx, |window, cx| window.click("new-file", cx));
    cx.run_until_parked();
    type_text(&fixture, cx, "turn.bm");
    fixture.press(cx, "escape");
    assert_eq!(rows(&fixture, cx), before);
    assert!(!is_there(&fixture, "turn.bm") && !is_there(&fixture, "rules/turn.bm"));
    fixture.with(cx, |window, cx| window.click("new-file", cx));
    cx.run_until_parked();
    fixture.press(cx, "enter");
    assert_eq!(rows(&fixture, cx), before);
    assert_eq!(fixture.files(cx), "[cws.bas]");
}

#[gpui_kit::test]
fn a_name_that_is_taken_leaves_the_box_open(cx: &mut TestAppContext) {
    let fixture = open(cx);
    rename(&fixture, cx, "army.bm", "Battle.bm");
    assert_eq!(fixture.label(cx, "name-refused"), "battle.bm exists already");
    assert!(is_there(&fixture, "rules/army.bm") && is_there(&fixture, "rules/battle.bm"));
    // Typing on takes the refusal away, and another name works.
    fixture.press(cx, &ctrl("a"));
    type_text(&fixture, cx, "a/b.bm");
    assert!(!has(&fixture, cx, "name-refused"));
    fixture.press(cx, "enter");
    assert!(fixture.label(cx, "name-refused").contains("cannot hold"));
    fixture.press(cx, &ctrl("a"));
    type_text(&fixture, cx, "navy.bm");
    fixture.press(cx, "enter");
    assert!(is_there(&fixture, "rules/navy.bm") && !is_there(&fixture, "rules/army.bm"));
}

#[gpui_kit::test]
fn only_the_letter_case_of_a_name_changes(cx: &mut TestAppContext) {
    let fixture = open(cx);
    double_click(&fixture, cx, "army.bm");
    rename(&fixture, cx, "army.bm, in front", "ARMY.bm");
    assert!(is_there(&fixture, "rules/ARMY.bm") && !is_there(&fixture, "rules/army.bm"));
    assert_eq!(fixture.files(cx), "cws.bas [ARMY.bm]");
}

#[gpui_kit::test]
fn f2_in_the_tree_renames_the_file(cx: &mut TestAppContext) {
    let fixture = open(cx);
    click(&fixture, cx, "army.bm");
    fixture.press(cx, "f2");
    // The part before the extension is selected.
    type_text(&fixture, cx, "army_rules");
    fixture.press(cx, "enter");
    assert!(is_there(&fixture, "rules/army_rules.bm") && !is_there(&fixture, "rules/army.bm"));
    assert!(status(&fixture, cx).starts_with("army.bm is now army_rules.bm"));
    assert!(rows(&fixture, cx).contains(&"army_rules.bm, in front".to_string()));
}

#[gpui_kit::test]
fn f2_and_delete_in_the_code_are_the_codes(cx: &mut TestAppContext) {
    let (fixture, server) = open_served(cx);
    fixture.click_code(cx);
    fixture.press(cx, "ctrl-home");
    fixture.press(cx, "f2");
    assert_eq!(server.sent("textDocument/prepareRename").len(), 1);
    assert!(!has(&fixture, cx, "file-name"));
    fixture.press(cx, "delete");
    assert!(fixture.code(cx).starts_with("RINT 1"));
    assert!(fixture.dialogs.questions().is_empty());
}

/// Another program writes a file while a name is typed: the box stays, and the tree is read once it is closed.
#[gpui_kit::test]
fn the_box_stays_when_the_tree_is_read_again(cx: &mut TestAppContext) {
    let fixture = open(cx);
    right_click(&fixture, cx, "rules");
    choose(&fixture, cx, "New File");
    type_text(&fixture, cx, "sup");
    std::fs::remove_file(fixture.scratch.0.join("cws/rules/battle.bm")).unwrap();
    come_back(&fixture, cx);
    assert_eq!(rows(&fixture, cx)[1], "Name of the new file");
    type_text(&fixture, cx, "ply.bm");
    fixture.press(cx, "enter");
    assert!(is_there(&fixture, "rules/supply.bm"));
    assert!(!rows(&fixture, cx).contains(&"battle.bm".to_string()));
}

// The menu.

#[gpui_kit::test]
fn the_menu_of_a_row_holds_what_can_be_done_with_it(cx: &mut TestAppContext) {
    let fixture = open(cx);
    let of_all = ["New File", "New Folder", "Reveal in File Explorer"];
    let of_row = ["Cut", "Copy", "Paste", "Copy Path", "Rename", "Delete"];
    right_click(&fixture, cx, "army.bm");
    assert_eq!(fixture.menu_items(cx), [&of_all[..], &of_row[..]].concat());
    choose(&fixture, cx, "Copy Path");
    let path = fixture.scratch.0.join("cws").join("rules").join("army.bm");
    let copied = cx.read_from_clipboard().and_then(|item| item.text());
    assert_eq!(copied, Some(path.display().to_string()));
    right_click(&fixture, cx, "rules");
    let with_find = [&of_all[..], &["Find in This Folder"], &of_row[..]].concat();
    assert_eq!(fixture.menu_items(cx), with_find);
}

#[gpui_kit::test]
fn a_right_click_beside_the_rows_is_about_the_folder_at_the_top(cx: &mut TestAppContext) {
    let fixture = open(cx);
    // In the middle of the view, which has fewer rows than that.
    fixture.with(cx, |window, cx| window.right_click("files", cx));
    cx.run_until_parked();
    let items = fixture.menu_items(cx);
    assert!(items.contains(&"Paste".to_string()) && !items.contains(&"Delete".to_string()));
    choose(&fixture, cx, "New File");
    type_text(&fixture, cx, "turn");
    fixture.press(cx, "enter");
    assert!(is_there(&fixture, "turn.bas"));
}

// What belongs to a file.

#[gpui_kit::test]
fn a_renamed_file_keeps_its_tab_changes_and_breakpoints(cx: &mut TestAppContext) {
    let (fixture, server) = open_served(cx);
    double_click(&fixture, cx, "army.bm");
    fixture.type_first(cx, "x");
    for key in ["down", "down", "down", "down", "f9"] {
        fixture.press(cx, key);
    }
    show_files(&fixture, cx);
    rename(&fixture, cx, "army.bm, in front", "army_rules.bm");
    assert_eq!(fixture.files(cx), "cws.bas [army_rules.bm*]");
    let rules = fixture.scratch.0.join("cws").join("rules");
    let marks =
        |name: &str, cx: &mut TestAppContext| cx.update(|cx| fixture.ide.read(cx).marked_lines(&rules.join(name)));
    assert_eq!(marks("army_rules.bm", cx), [4]);
    assert_eq!(marks("army.bm", cx), [0u32; 0]);
    let named = |sent: Vec<Value>, name: &str| {
        let uri = json!(file_uri(&rules.join(name)));
        sent.iter().any(|params| params["textDocument"]["uri"] == uri)
    };
    assert!(named(server.sent("textDocument/didClose"), "army.bm"));
    assert!(named(server.sent("textDocument/didOpen"), "army_rules.bm"));
    fixture.click_code(cx);
    fixture.press(cx, SAVE);
    assert!(text(&fixture, "rules/army_rules.bm").starts_with("xSUB army"));
    assert!(!is_there(&fixture, "rules/army.bm"));
}

#[gpui_kit::test]
fn the_versions_and_the_command_line_go_along(cx: &mut TestAppContext) {
    let fixture = open(cx);
    let path = fixture.scratch.0.join("cws").join("cws.bas");
    let data = fixture.scratch.0.join("data");
    let options = Options {
        arguments: "/fast".into(),
        ..Options::default()
    };
    RunOptions::new(&data).set(&path, true, options.clone()).unwrap();
    for _ in 0..5 {
        fixture.type_first(cx, "x");
        fixture.press(cx, SAVE);
    }
    fixture.choose(cx, "File", "History of This File");
    let versions = |cx: &mut TestAppContext| cx.update(|cx| fixture.ide.read(cx).versions_listed());
    let before = versions(cx);
    assert!(before >= 5);
    show_files(&fixture, cx);
    rename(&fixture, cx, "cws.bas, in front", "game.bas");
    assert_eq!(versions(cx), before);
    let game = path.with_file_name("game.bas");
    assert_eq!(RunOptions::new(&data).get(&game, true), options);
}

#[gpui_kit::test]
fn the_tabs_of_a_renamed_folder_follow(cx: &mut TestAppContext) {
    let fixture = open(cx);
    double_click(&fixture, cx, "army.bm");
    click(&fixture, cx, "deep");
    rename(&fixture, cx, "rules", "law");
    assert_eq!(fixture.files(cx), "cws.bas [army.bm]");
    let path = cx.update(|cx| fixture.ide.read(cx).path().to_path_buf());
    assert_eq!(path, fixture.scratch.0.join("cws").join("law").join("army.bm"));
    // Its folders are open as before.
    let rows = rows(&fixture, cx);
    assert_eq!(rows[..5], ["law", "deep", "city.bm", "army.bm, in front", "battle.bm"]);
    assert!(!has(&fixture, cx, "file-changed"));
}

/// Plain text and BASIC have other editors. The unsaved text goes along all the same.
#[gpui_kit::test]
fn a_file_that_becomes_plain_text_keeps_its_changes(cx: &mut TestAppContext) {
    let fixture = open(cx);
    double_click(&fixture, cx, "supply.bm");
    fixture.type_first(cx, "x");
    show_files(&fixture, cx);
    rename(&fixture, cx, "supply.bm, in front", "supply.txt");
    assert_eq!(fixture.files(cx), "cws.bas [supply.txt*]");
    assert!(fixture.code(cx).starts_with("xSUB supply"));
    fixture.click_code(cx);
    fixture.press(cx, SAVE);
    assert!(text(&fixture, "supply.txt").starts_with("xSUB supply"));
}

// Cut, copy, paste and drag.

#[gpui_kit::test]
fn copies_stand_beside_the_file(cx: &mut TestAppContext) {
    let fixture = open(cx);
    right_click(&fixture, cx, "supply.bm");
    assert!(paste_is_off(&fixture, cx), "nothing was copied yet");
    choose(&fixture, cx, "Copy");
    // The keys are in the tree, where the file is not chosen yet.
    click(&fixture, cx, "supply.bm");
    fixture.press(cx, &ctrl("v"));
    fixture.press(cx, &ctrl("v"));
    assert_eq!(text(&fixture, "supply copy.bm"), text(&fixture, "supply.bm"));
    assert!(is_there(&fixture, "supply copy 2.bm"));
}

/// Whether Paste is off in the menu that is open.
fn paste_is_off(fixture: &Fixture, cx: &mut TestAppContext) -> bool {
    let ix = place_in_menu(fixture, cx, "Paste").unwrap();
    fixture.with(cx, |window, _| {
        window.within("popup-menu").find(ix).disabled() == Some(true)
    })
}

#[gpui_kit::test]
fn a_cut_file_moves(cx: &mut TestAppContext) {
    let fixture = open(cx);
    click(&fixture, cx, "supply.bm");
    fixture.press(cx, &ctrl("x"));
    right_click(&fixture, cx, "rules");
    choose(&fixture, cx, "Paste");
    assert!(is_there(&fixture, "rules/supply.bm") && !is_there(&fixture, "supply.bm"));
    assert!(status(&fixture, cx).starts_with("supply.bm is in rules now"));
    right_click(&fixture, cx, "rules");
    assert!(paste_is_off(&fixture, cx), "it was pasted");
}

#[gpui_kit::test]
fn a_cut_file_stays_when_it_cannot_move(cx: &mut TestAppContext) {
    let fixture = open(cx);
    click(&fixture, cx, "deep");
    paste(&fixture, cx, "Cut", "rules", "deep");
    assert!(status(&fixture, cx).contains("a folder cannot be moved into itself"));
    fixture.write("cws/Battle.bm", "\n");
    come_back(&fixture, cx);
    paste(&fixture, cx, "Cut", "Battle.bm", "rules");
    assert!(status(&fixture, cx).contains("battle.bm exists already in rules"));
    assert!(is_there(&fixture, "Battle.bm") && is_there(&fixture, "rules/battle.bm"));
}

#[gpui_kit::test]
fn dragging_moves_only_after_a_yes(cx: &mut TestAppContext) {
    let fixture = open(cx);
    drag(&fixture, cx, "supply.bm", "rules");
    assert_eq!(fixture.dialogs.questions(), ["move supply.bm into rules"]);
    assert!(is_there(&fixture, "supply.bm"));
    fixture.dialogs.answer_yes(true);
    drag(&fixture, cx, "supply.bm", "rules");
    assert!(is_there(&fixture, "rules/supply.bm") && !is_there(&fixture, "supply.bm"));
}

#[gpui_kit::test]
fn a_file_is_dragged_onto_the_name_of_the_folder(cx: &mut TestAppContext) {
    let fixture = open(cx);
    fixture.dialogs.answer_yes(true);
    let from = row(&fixture, cx, "battle.bm");
    fixture.with(cx, |window, cx| {
        let from = window.within("files").find(("file", from)).bounds().center();
        let to = window.find("folder-name").bounds().center();
        window.drag(from, to, cx);
    });
    cx.run_until_parked();
    assert!(is_there(&fixture, "battle.bm") && !is_there(&fixture, "rules/battle.bm"));
}

/// Another program may make a file of that name while the server is asked for the lines.
#[gpui_kit::test]
fn a_file_that_came_there_meanwhile_is_not_replaced(cx: &mut TestAppContext) {
    let (fixture, server) = open_served(cx);
    server.hold("workspace/willRenameFiles");
    rename(&fixture, cx, "army.bm", "navy.bm");
    fixture.write("cws/rules/navy.bm", "mine\n");
    server.release(Value::Null);
    cx.run_until_parked();
    assert_eq!(fixture.label(cx, "name-refused"), "navy.bm exists already");
    assert_eq!(text(&fixture, "rules/navy.bm"), "mine\n");
    assert!(text(&fixture, "rules/army.bm").starts_with("SUB army"));
    fixture.press(cx, "escape");

    fixture.dialogs.answer_yes(true);
    drag(&fixture, cx, "supply.bm", "rules");
    fixture.write("cws/rules/supply.bm", "mine\n");
    server.release(Value::Null);
    cx.run_until_parked();
    assert_eq!(
        status(&fixture, cx),
        "supply.bm was not moved: supply.bm exists already"
    );
    assert_eq!(text(&fixture, "rules/supply.bm"), "mine\n");
    assert!(text(&fixture, "supply.bm").starts_with("SUB supply"));
}

/// The tab of a deleted file with unsaved changes keeps its path, which no other tab may get.
#[gpui_kit::test]
fn a_path_that_another_tab_has_is_refused(cx: &mut TestAppContext) {
    let fixture = open(cx);
    double_click(&fixture, cx, "army.bm");
    fixture.type_first(cx, "x");
    show_files(&fixture, cx);
    fixture.dialogs.answer_yes(true);
    right_click(&fixture, cx, "army.bm, in front");
    choose(&fixture, cx, "Delete");
    rename(&fixture, cx, "battle.bm", "army.bm");
    let refused = fixture.label(cx, "name-refused");
    assert_eq!(refused, "army.bm is open in another tab; close it first");
    assert!(is_there(&fixture, "rules/battle.bm") && !is_there(&fixture, "rules/army.bm"));
    fixture.press(cx, "escape");
    // A folder may bring a file to that path too.
    fixture.dialogs.answer_yes(true);
    right_click(&fixture, cx, "rules");
    choose(&fixture, cx, "Delete");
    fixture.write("cws/law/a.bm", "\n");
    come_back(&fixture, cx);
    rename(&fixture, cx, "law", "rules");
    assert_eq!(fixture.label(cx, "name-refused"), refused);
    assert!(is_there(&fixture, "law"));
}

// Delete.

#[gpui_kit::test]
fn a_deleted_file_goes_to_the_recycle_bin_with_its_tab(cx: &mut TestAppContext) {
    let fixture = open(cx);
    click(&fixture, cx, "supply.bm");
    fixture.press(cx, "delete");
    assert_eq!(fixture.dialogs.questions(), ["delete the file supply.bm"]);
    assert!(is_there(&fixture, "supply.bm"), "it was answered with Cancel");
    fixture.dialogs.answer_yes(true);
    fixture.press(cx, "delete");
    assert_eq!(
        fixture.dialogs.recycled(),
        [fixture.scratch.0.join("cws").join("supply.bm")]
    );
    assert!(!rows(&fixture, cx).iter().any(|row| row.starts_with("supply")));
    assert_eq!(fixture.files(cx), "[cws.bas]");
}

#[gpui_kit::test]
fn a_deleted_file_with_unsaved_changes_keeps_its_tab(cx: &mut TestAppContext) {
    let fixture = open(cx);
    double_click(&fixture, cx, "army.bm");
    fixture.type_first(cx, "x");
    show_files(&fixture, cx);
    fixture.dialogs.answer_yes(true);
    right_click(&fixture, cx, "rules");
    choose(&fixture, cx, "Delete");
    assert_eq!(fixture.files(cx), "cws.bas [army.bm*]");
    std::fs::create_dir_all(fixture.scratch.0.join("cws/rules")).unwrap();
    fixture.click_code(cx);
    fixture.press(cx, SAVE);
    assert!(text(&fixture, "rules/army.bm").starts_with("xSUB army"));
}

#[gpui_kit::test]
fn the_files_of_a_deleted_folder_leave_the_recent_ones(cx: &mut TestAppContext) {
    let fixture = open(cx);
    double_click(&fixture, cx, "army.bm");
    show_files(&fixture, cx);
    let recent = || crate::session::Recent::new(&fixture.scratch.0.join("data")).list();
    assert_eq!(recent().len(), 2);
    fixture.dialogs.answer_yes(true);
    right_click(&fixture, cx, "rules");
    choose(&fixture, cx, "Delete");
    assert_eq!(recent(), [fixture.scratch.0.join("cws/cws.bas")]);
}

#[gpui_kit::test]
fn a_deletion_that_fails_says_why(cx: &mut TestAppContext) {
    let fixture = open(cx);
    fixture.dialogs.recycle_with(Err("its path is too long".into()));
    fixture.dialogs.answer_yes(true);
    click(&fixture, cx, "supply.bm");
    fixture.press(cx, "delete");
    assert_eq!(status(&fixture, cx), "supply.bm was not deleted: its path is too long");
    assert_eq!(fixture.files(cx), "cws.bas [supply.bm]");
    // Windows warned that it deletes for good, and the user said no.
    fixture.dialogs.recycle_with(Ok(false));
    fixture.dialogs.answer_yes(true);
    fixture.press(cx, "delete");
    assert!(is_there(&fixture, "supply.bm"));
}

// The lines that include a file.

/// A change of a line of a file of the program, from 0, from column 12 on.
fn change(fixture: &Fixture, file: &str, line: u32, end: u32, new: &str) -> (String, Value) {
    let uri = file_uri(&fixture.scratch.0.join("cws").join(file));
    let place = |character: u32| json!({ "line": line, "character": character });
    let edit = json!({ "range": { "start": place(12), "end": place(end) }, "newText": new });
    (uri, json!([edit]))
}

/// The server's answer for `rules/army.bm`, which becomes `army_rules.bm`.
fn answer_two(fixture: &Fixture, server: &StandIn) {
    let changes: serde_json::Map<String, Value> = [
        change(fixture, "cws.bas", 1, 25, "rules/army_rules.bm"),
        change(fixture, "tests/rules_test.bas", 0, 28, "../rules/army_rules.bm"),
    ]
    .into_iter()
    .collect();
    server.answer("workspace/willRenameFiles", json!({ "changes": changes }));
}

#[gpui_kit::test]
fn both_lines_are_offered_and_changed_on_disk(cx: &mut TestAppContext) {
    let (fixture, server) = open_served(cx);
    answer_two(&fixture, &server);
    fixture.dialogs.answer_lines(LinesAnswer::Change);
    rename(&fixture, cx, "army.bm", "army_rules.bm");
    let asked = &server.sent("workspace/willRenameFiles")[0];
    let cws = fixture.scratch.0.join("cws");
    assert_eq!(asked["searchIn"], json!(file_uri(&cws)));
    let test = Path::new("tests").join("rules_test.bas");
    let lines = ["cws.bas, line 2".to_string(), format!("{}, line 1", test.display())];
    assert_eq!(fixture.dialogs.lines_asked(), [lines]);
    assert_eq!(fixture.dialogs.questions(), ["change the lines of army.bm"]);
    assert_eq!(text(&fixture, "cws.bas"), "PRINT 1\n'$INCLUDE: 'rules/army_rules.bm'\n");
    assert_eq!(
        text(&fixture, "tests/rules_test.bas"),
        "'$INCLUDE: '../rules/army_rules.bm'\nPRINT 2\n"
    );
    assert_eq!(
        fixture.files(cx),
        "[cws.bas]",
        "no tab is opened, and the open file is saved"
    );
    assert!(status(&fixture, cx).contains("2 lines in 2 files changed"));
    // One step of Undo in the open file.
    fixture.click_code(cx);
    fixture.press(cx, &ctrl("z"));
    assert_eq!(fixture.code(cx), "PRINT 1\n'$INCLUDE: 'rules/army.bm'\n");
}

#[gpui_kit::test]
fn the_lines_are_left(cx: &mut TestAppContext) {
    let (fixture, server) = open_served(cx);
    answer_two(&fixture, &server);
    rename(&fixture, cx, "army.bm", "army_rules.bm");
    assert_eq!(fixture.dialogs.lines_asked().len(), 1);
    assert!(text(&fixture, "cws.bas").contains("rules/army.bm"));
    assert!(text(&fixture, "tests/rules_test.bas").contains("rules/army.bm"));
    assert!(is_there(&fixture, "rules/army_rules.bm"));
}

/// The server names a moved file by its old place, where its own line is no more.
#[gpui_kit::test]
fn a_moved_files_own_line_is_changed_at_its_new_place(cx: &mut TestAppContext) {
    let (fixture, server) = open_served(cx);
    fixture.write("cws/rules/battle.bm", "'$INCLUDE: 'leaders.bm'\n");
    let (uri, edits) = change(&fixture, "rules/battle.bm", 0, 22, "rules/leaders.bm");
    server.answer("workspace/willRenameFiles", json!({ "changes": { uri: edits } }));
    fixture.dialogs.answer_lines(LinesAnswer::Change);
    click(&fixture, cx, "battle.bm");
    fixture.press(cx, &ctrl("x"));
    right_click(&fixture, cx, "cws.bas");
    choose(&fixture, cx, "Paste");
    assert_eq!(text(&fixture, "battle.bm"), "'$INCLUDE: 'rules/leaders.bm'\n");
}

#[gpui_kit::test]
fn a_file_that_no_line_names_asks_nothing(cx: &mut TestAppContext) {
    let (fixture, _server) = open_served(cx);
    rename(&fixture, cx, "supply.bm", "store.bm");
    assert!(fixture.dialogs.lines_asked().is_empty());
    assert_eq!(status(&fixture, cx), "supply.bm is now store.bm");
}

#[gpui_kit::test]
fn always_change_them_asks_no_more_and_can_be_taken_back(cx: &mut TestAppContext) {
    let (fixture, server) = open_served(cx);
    answer_two(&fixture, &server);
    fixture.dialogs.answer_lines(LinesAnswer::Always);
    rename(&fixture, cx, "army.bm", "army_rules.bm");
    assert!(text(&fixture, "tests/rules_test.bas").contains("army_rules"));
    let settings = std::fs::read_to_string(fixture.scratch.0.join("data/settings.json")).unwrap();
    let settings: Value = serde_json::from_str(&settings).unwrap();
    assert_eq!(settings["files"]["include_lines"], json!("always"));

    let (uri, edits) = change(&fixture, "cws.bas", 1, 31, "rules/host.bm");
    server.answer("workspace/willRenameFiles", json!({ "changes": { uri: edits } }));
    rename(&fixture, cx, "army_rules.bm", "host.bm");
    assert_eq!(fixture.dialogs.lines_asked().len(), 1, "it is not asked again");
    assert!(status(&fixture, cx).contains("1 line in 1 file changed"));
    assert!(text(&fixture, "cws.bas").contains("'rules/host.bm'"));

    fixture.choose(cx, "File", "Settings…");
    fixture.with(cx, |window, cx| {
        let down = ScrollDelta::Pixels(point(px(0.), px(-250.)));
        window.scroll("settings", down, cx);
        window.render_frame(cx);
        window.click("set-include-lines", cx);
    });
    cx.run_until_parked();
    let (uri, edits) = change(&fixture, "cws.bas", 1, 25, "rules/army.bm");
    server.answer("workspace/willRenameFiles", json!({ "changes": { uri: edits } }));
    rename(&fixture, cx, "host.bm", "army.bm");
    assert_eq!(fixture.dialogs.lines_asked().len(), 2, "it asks again");
}

#[gpui_kit::test]
fn a_file_with_unsaved_changes_is_not_saved(cx: &mut TestAppContext) {
    let (fixture, server) = open_served(cx);
    fixture.type_first(cx, "x");
    show_files(&fixture, cx);
    answer_two(&fixture, &server);
    fixture.dialogs.answer_lines(LinesAnswer::Change);
    rename(&fixture, cx, "army.bm", "army_rules.bm");
    assert_eq!(fixture.files(cx), "[cws.bas*]");
    assert_eq!(fixture.code(cx), "xPRINT 1\n'$INCLUDE: 'rules/army_rules.bm'\n");
    assert_eq!(text(&fixture, "cws.bas"), "PRINT 1\n'$INCLUDE: 'rules/army.bm'\n");
}

#[gpui_kit::test]
fn no_line_is_changed_when_a_file_cannot_be_written(cx: &mut TestAppContext) {
    let (fixture, server) = open_served(cx);
    answer_two(&fixture, &server);
    fixture.dialogs.answer_lines(LinesAnswer::Change);
    let test = fixture.scratch.0.join("cws/tests/rules_test.bas");
    let as_before = std::fs::metadata(&test).unwrap().permissions();
    let mut read_only = as_before.clone();
    read_only.set_readonly(true);
    std::fs::set_permissions(&test, read_only).unwrap();
    rename(&fixture, cx, "army.bm", "army_rules.bm");
    std::fs::set_permissions(&test, as_before).unwrap();
    assert!(text(&fixture, "cws.bas").contains("rules/army.bm"));
    assert!(fixture.code(cx).contains("rules/army.bm"));
    let status = status(&fixture, cx);
    assert!(status.contains("rules_test.bas cannot be written"), "{status}");
    assert!(is_there(&fixture, "rules/army_rules.bm"));
}

/// `é` is one byte in code page 437, and the file has lines of both endings.
#[gpui_kit::test]
fn a_closed_file_keeps_its_other_bytes(cx: &mut TestAppContext) {
    let (fixture, server) = open_served(cx);
    let test = fixture.write(
        "cws/tests/rules_test.bas",
        b"'$INCLUDE: '../rules/army.bm' '\x82\r\nPRINT 1\nPRINT \"\x82\"\r\n",
    );
    answer_two(&fixture, &server);
    fixture.dialogs.answer_lines(LinesAnswer::Change);
    rename(&fixture, cx, "army.bm", "army_rules.bm");
    assert_eq!(
        std::fs::read(test).unwrap(),
        b"'$INCLUDE: '../rules/army_rules.bm' '\x82\r\nPRINT 1\nPRINT \"\x82\"\r\n"
    );
}

#[gpui_kit::test]
fn a_server_that_cannot_look_for_the_lines_is_said(cx: &mut TestAppContext) {
    let scratch = Scratch::new();
    write_rules(&scratch.0);
    let (client, server) = StandIn::client();
    let fixture = prepare(Fixture::open_in(cx, scratch, Some(client)), cx);
    rename(&fixture, cx, "army.bm", "army_rules.bm");
    assert!(server.sent("workspace/willRenameFiles").is_empty());
    assert!(is_there(&fixture, "rules/army_rules.bm"));
    assert!(status(&fixture, cx).contains("were not looked for"));
}

#[gpui_kit::test]
fn a_server_that_does_not_answer_is_waited_for_a_while(cx: &mut TestAppContext) {
    let (fixture, server) = open_served(cx);
    server.hold("workspace/willRenameFiles");
    rename(&fixture, cx, "army.bm", "army_rules.bm");
    assert!(is_there(&fixture, "rules/army.bm"), "it is still asked");
    assert!(has(&fixture, cx, "file-name"));
    cx.executor().advance_clock(std::time::Duration::from_secs(6));
    cx.run_until_parked();
    assert!(is_there(&fixture, "rules/army_rules.bm"));
    assert!(status(&fixture, cx).contains("the language server did not answer"));
}

#[gpui_kit::test]
fn escape_while_the_server_is_asked_renames_nothing(cx: &mut TestAppContext) {
    let (fixture, server) = open_served(cx);
    server.hold("workspace/willRenameFiles");
    rename(&fixture, cx, "army.bm", "army_rules.bm");
    fixture.press(cx, "escape");
    server.release(Value::Null);
    cx.run_until_parked();
    assert!(is_there(&fixture, "rules/army.bm") && !is_there(&fixture, "rules/army_rules.bm"));
}

#[gpui_kit::test]
fn what_the_server_says_about_a_module_is_shown(cx: &mut TestAppContext) {
    let (fixture, server) = open_served(cx);
    let says = "`IMPORT` finds a module by the name of its file. Check the lines that import `Supply`.";
    server.hold("workspace/willRenameFiles");
    rename(&fixture, cx, "supply.bm", "store.bm");
    server.notify("window/showMessage", json!({ "type": 2, "message": says }));
    cx.run_until_parked();
    server.release(Value::Null);
    cx.run_until_parked();
    assert_eq!(status(&fixture, cx), format!("supply.bm is now store.bm. {says}"));
}

/// The folder that is shown is the one the user opened, also when the renamed file is in front.
#[gpui_kit::test]
fn an_opened_folder_stays_after_a_rename(cx: &mut TestAppContext) {
    let fixture = open(cx);
    open_folder(&fixture, cx, "cws");
    rename(&fixture, cx, "rules", "law");
    assert_eq!(fixture.label(cx, "folder-name"), "cws");
    assert!(rows(&fixture, cx).contains(&"law".to_string()));
}
