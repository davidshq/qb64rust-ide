//! Tests of Find in Files and Replace, in the whole window (OpenSpec change `files-and-search`, groups 4 and 5).

use std::path::PathBuf;

use gpui_kit::TestAppContext;
use gpui_kit::test::TestWindowExt;
use serde_json::json;

use crate::lsp_client::{StandIn, file_uri};
use crate::setup::CloseAnswer;
use crate::window_tests::{Fixture, SAVE, Scratch};

/// Ctrl, or Cmd on macOS, with a key.
fn ctrl(key: &str) -> String {
    let modifier = if cfg!(target_os = "macos") { "cmd" } else { "ctrl" };
    format!("{modifier}-{key}")
}

/// Opens the window with a program of several folders on disk, and its main file in front.
fn open_program(cx: &mut TestAppContext) -> Fixture {
    let fixture = Fixture::open(cx);
    for (name, text) in [
        ("cws/commands/army.bm", "SUB MoveArmy\n  Supply = 1\nEND SUB\n"),
        (
            "cws/commands/navy.bm",
            "' supply by sea\nPRINT \"SUPPLY\"; army.strength\n",
        ),
        ("cws/title.png", "Supply\0"),
        ("cws/readme.txt", "How supply works.\n"),
    ] {
        fixture.write(name, text);
    }
    fixture.open_file(cx, "cws/cws.bas", "'$INCLUDE: 'commands/army.bm'\nSupply = 2\n");
    fixture
}

/// Brings a file of the scratch folder to the front, and opens it when it is not open.
fn open_file(fixture: &Fixture, cx: &mut TestAppContext, name: &str) {
    fixture.dialogs.answer(fixture.scratch.0.join(name));
    fixture.choose(cx, "File", "Open…");
}

/// Presses Ctrl+Shift+F.
fn open_find(fixture: &Fixture, cx: &mut TestAppContext) {
    fixture.press(cx, &ctrl("shift-f"));
}

/// Types where the keys are.
fn type_text(fixture: &Fixture, cx: &mut TestAppContext, text: &str) {
    fixture.with(cx, |window, cx| window.input(text, cx));
    cx.run_until_parked();
}

/// Searches for a text, and gives what the tab says.
fn find(fixture: &Fixture, cx: &mut TestAppContext, text: &str) -> String {
    open_find(fixture, cx);
    type_text(fixture, cx, text);
    fixture.press(cx, "enter");
    fixture.label(cx, "find-title")
}

/// What the rows in view say. There is room for four.
fn rows(fixture: &Fixture, cx: &mut TestAppContext) -> Vec<String> {
    fixture.with(cx, |window, _| {
        (0usize..)
            .map_while(|ix| window.try_find(("use", ix)))
            .filter_map(|row| row.label().map(str::to_string))
            .collect()
    })
}

/// Clicks an element.
fn click(fixture: &Fixture, cx: &mut TestAppContext, id: impl Into<gpui_kit::ElementId>) {
    let id = id.into();
    fixture.with(cx, |window, cx| window.click(id, cx));
    cx.run_until_parked();
}

/// What the search box holds.
fn box_text(fixture: &Fixture, cx: &mut TestAppContext) -> String {
    cx.update(|cx| fixture.ide.read(cx).find_text(cx))
}

/// Whether the window has an element with this id.
fn has(fixture: &Fixture, cx: &mut TestAppContext, id: &'static str) -> bool {
    fixture.with(cx, |window, _| window.try_find(id).is_some())
}

/// What the button for Replace says, and whether it can be used.
fn replace_button(fixture: &Fixture, cx: &mut TestAppContext) -> (String, bool) {
    fixture.with(cx, |window, _| {
        let button = window.find("replace-found");
        (
            button.label().unwrap_or_default().to_string(),
            button.disabled() != Some(true),
        )
    })
}

/// Types the new text and clicks Replace.
fn replace(fixture: &Fixture, cx: &mut TestAppContext, new: &str) {
    let id = cx.update(|cx| fixture.ide.read(cx).new_text_box().entity_id());
    click(fixture, cx, ("input", id));
    fixture.press(cx, &ctrl("a"));
    if new.is_empty() {
        fixture.press(cx, "backspace");
    } else {
        type_text(fixture, cx, new);
    }
    click(fixture, cx, "replace-found");
}

/// What a file of the scratch folder holds on disk.
fn on_disk(fixture: &Fixture, name: &str) -> Vec<u8> {
    std::fs::read(fixture.scratch.0.join(name)).unwrap()
}

// Searching.

#[gpui_kit::test]
fn the_key_searches_the_folder_for_the_selected_text(cx: &mut TestAppContext) {
    let fixture = open_program(cx);
    open_file(&fixture, cx, "cws/commands/army.bm");
    fixture.click_code(cx);
    fixture.press(cx, &ctrl("home"));
    for key in ["down", "right", "right"] {
        fixture.press(cx, key);
    }
    for _ in 0.."Supply".len() {
        fixture.press(cx, "shift-right");
    }
    open_find(&fixture, cx);
    assert_eq!(fixture.label(cx, "bottom-panel"), "Find Results");
    assert_eq!(box_text(&fixture, cx), "Supply");
    assert_eq!(fixture.label(cx, "find-place"), "in cws");
    fixture.press(cx, "enter");
    assert_eq!(fixture.label(cx, "find-title"), "Supply: 5 matches in 4 files, in cws");
    let army = PathBuf::from("commands").join("army.bm").display().to_string();
    let navy = PathBuf::from("commands").join("navy.bm").display().to_string();
    assert_eq!(
        rows(&fixture, cx),
        [
            format!("{army}, line 2: Supply = 1"),
            format!("{navy}, line 1: ' supply by sea"),
            format!("{navy}, line 2: PRINT \"SUPPLY\"; army.strength"),
            "cws.bas, line 2: Supply = 2".into(),
        ]
    );
    assert!(!has(&fixture, cx, "help-panel"), "a search opens no other panel");
}

#[gpui_kit::test]
fn the_box_keeps_the_last_text_when_none_is_selected(cx: &mut TestAppContext) {
    let fixture = open_program(cx);
    find(&fixture, cx, "sea");
    fixture.click_code(cx);
    open_find(&fixture, cx);
    assert_eq!(box_text(&fixture, cx), "sea");
    // It is selected, so typing takes its place. A selection of more than one line is not used.
    type_text(&fixture, cx, "x");
    assert_eq!(box_text(&fixture, cx), "x");
    fixture.click_code(cx);
    fixture.press(cx, &ctrl("a"));
    open_find(&fixture, cx);
    assert_eq!(box_text(&fixture, cx), "sea");
}

#[gpui_kit::test]
fn find_in_files_is_in_the_search_menu(cx: &mut TestAppContext) {
    let fixture = open_program(cx);
    fixture.choose(cx, "Search", "Find in Files…");
    assert_eq!(fixture.label(cx, "bottom-panel"), "Find Results");
    type_text(&fixture, cx, "typed");
    assert_eq!(box_text(&fixture, cx), "typed");
}

#[gpui_kit::test]
fn a_program_never_saved_is_searched(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    fixture.type_first(cx, "Retreat 7\n");
    assert_eq!(
        find(&fixture, cx, "retreat"),
        "retreat: 1 match in 1 file, in the open files"
    );
    assert_eq!(rows(&fixture, cx), ["Untitled, line 1: Retreat 7"]);
}

#[gpui_kit::test]
fn the_program_of_the_start_is_not_searched_with_a_folder(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    // Its first lines hold a PRINT.
    assert!(find(&fixture, cx, "print").starts_with("print: 1 match"));
    fixture.write("games/readme.txt", "nothing\n");
    fixture.dialogs.answer(fixture.scratch.0.join("games"));
    fixture.choose(cx, "File", "Open Folder…");
    let title = find(&fixture, cx, "print");
    assert_eq!(title, "print was not found; looked in 1 file in games");
    // Once it is changed, it is the user's.
    fixture.type_first(cx, "' mine\n");
    assert!(find(&fixture, cx, "mine").starts_with("mine: 1 match in 1 file"));
}

#[gpui_kit::test]
fn nothing_found_says_how_many_files_were_looked_in(cx: &mut TestAppContext) {
    let fixture = open_program(cx);
    let title = find(&fixture, cx, "retreat");
    assert_eq!(title, "retreat was not found; looked in 4 files in cws");
    assert!(rows(&fixture, cx).is_empty());
    assert_eq!(replace_button(&fixture, cx), ("Replace".into(), false));
}

#[gpui_kit::test]
fn an_empty_box_searches_nothing(cx: &mut TestAppContext) {
    let fixture = open_program(cx);
    open_find(&fixture, cx);
    let before = fixture.label(cx, "find-title");
    fixture.press(cx, "enter");
    assert_eq!(fixture.label(cx, "find-title"), before);
}

#[gpui_kit::test]
fn one_folder_is_searched_until_the_next_key(cx: &mut TestAppContext) {
    let fixture = open_program(cx);
    fixture.press(cx, &ctrl("shift-e"));
    fixture.with(cx, |window, cx| {
        window.within("files").right_click(("file", 0usize), cx)
    });
    cx.run_until_parked();
    let items = fixture.menu_items(cx);
    assert_eq!(items, ["Find in This Folder", "Show in Explorer"]);
    fixture.with(cx, |window, cx| window.within("popup-menu").click(0usize, cx));
    cx.run_until_parked();
    assert_eq!(fixture.label(cx, "find-place"), "in commands");
    type_text(&fixture, cx, "supply");
    fixture.press(cx, "enter");
    let title = fixture.label(cx, "find-title");
    assert_eq!(title, "supply: 3 matches in 2 files, in commands");
    assert_eq!(rows(&fixture, cx)[0], "army.bm, line 2: Supply = 1");
    assert_eq!(find(&fixture, cx, "supply"), "supply: 5 matches in 4 files, in cws");
}

#[gpui_kit::test]
fn the_choices_count_case_and_whole_words(cx: &mut TestAppContext) {
    let fixture = open_program(cx);
    assert!(find(&fixture, cx, "army").starts_with("army: 3 matches in 3 files"));
    click(&fixture, cx, "whole-word");
    // The keys are in the box again, where Enter searches.
    fixture.press(cx, "enter");
    let title = fixture.label(cx, "find-title");
    assert!(title.starts_with("army: 2 matches in 2 files"), "{title}");
    click(&fixture, cx, "match-case");
    assert!(find(&fixture, cx, "SUPPLY").starts_with("SUPPLY: 1 match in 1 file"));
}

#[gpui_kit::test]
fn an_open_file_is_searched_as_it_is_in_the_window(cx: &mut TestAppContext) {
    let fixture = open_program(cx);
    fixture.type_first(cx, "CALL Retreat\n");
    assert!(find(&fixture, cx, "Retreat").starts_with("Retreat: 1 match in 1 file"));
    assert_eq!(rows(&fixture, cx), ["cws.bas, line 1: CALL Retreat"]);
    // An open file that is gone from the disk is still in the window.
    std::fs::remove_file(fixture.scratch.0.join("cws/cws.bas")).unwrap();
    assert!(find(&fixture, cx, "Retreat").starts_with("Retreat: 1 match in 1 file"));
}

#[gpui_kit::test]
fn what_git_ignores_is_left_out_unless_it_is_open(cx: &mut TestAppContext) {
    let fixture = open_program(cx);
    fixture.write("cws/.gitignore", "build/\n");
    fixture.write("cws/build/copy.bas", "Supply = 3\n");
    assert!(find(&fixture, cx, "supply").starts_with("supply: 5 matches in 4 files"));
    open_file(&fixture, cx, "cws/build/copy.bas");
    assert!(find(&fixture, cx, "supply").starts_with("supply: 6 matches in 5 files"));
}

#[gpui_kit::test]
fn a_very_large_file_is_counted(cx: &mut TestAppContext) {
    let fixture = open_program(cx);
    fixture.write("cws/log.txt", "supply\n".repeat(700_000));
    let title = find(&fixture, cx, "sea");
    assert!(title.ends_with(". 1 file over 4 MB was not searched"), "{title}");
}

#[gpui_kit::test]
fn a_click_goes_to_the_line_and_go_back_returns(cx: &mut TestAppContext) {
    let fixture = open_program(cx);
    find(&fixture, cx, "supply");
    click(&fixture, cx, ("use", 0usize));
    assert_eq!(fixture.files(cx), "cws.bas [army.bm]");
    assert_eq!(fixture.cursor(cx), (2, 3));
    assert_eq!(rows(&fixture, cx).len(), 4);
    fixture.choose(cx, "Search", "Go Back");
    assert_eq!(fixture.files(cx), "[cws.bas] army.bm");
}

#[gpui_kit::test]
fn a_click_on_a_file_deleted_since_says_so(cx: &mut TestAppContext) {
    let fixture = open_program(cx);
    find(&fixture, cx, "sea");
    std::fs::remove_file(fixture.scratch.0.join("cws/commands/navy.bm")).unwrap();
    click(&fixture, cx, ("use", 0usize));
    assert_eq!(fixture.files(cx), "[cws.bas]");
    let status = fixture.label(cx, "status");
    assert!(status.contains("navy.bm"), "{status}");
}

#[gpui_kit::test]
fn a_click_on_a_program_closed_unsaved_says_so(cx: &mut TestAppContext) {
    let fixture = open_program(cx);
    fixture.choose(cx, "File", "New");
    fixture.type_first(cx, "gone = 1\n");
    assert!(find(&fixture, cx, "gone").starts_with("gone: 1 match"));
    fixture.click_code(cx);
    fixture.dialogs.answer_close(CloseAnswer::DontSave);
    fixture.press(cx, &ctrl("w"));
    assert_eq!(fixture.files(cx), "[cws.bas]");
    click(&fixture, cx, ("use", 0usize));
    let status = fixture.label(cx, "status");
    assert!(status.contains("a program that was never saved"), "{status}");
    replace(&fixture, cx, "x");
    let trouble = fixture.label(cx, "find-trouble");
    assert!(trouble.contains("a program that was never saved"), "{trouble}");
}

#[gpui_kit::test]
fn the_uses_of_a_name_take_the_place_of_a_search(cx: &mut TestAppContext) {
    let (client, server) = StandIn::client();
    let fixture = Fixture::open_with(cx, Some(client));
    let path = fixture.open_file(cx, "game.bas", "greet = 1\nPRINT greet\n");
    assert!(find(&fixture, cx, "greet").starts_with("greet: 2 matches"));
    assert!(has(&fixture, cx, "replace-found"));
    server.answer(
        "textDocument/references",
        json!([{"uri": file_uri(&path), "range": {
            "start": {"line": 0, "character": 0}, "end": {"line": 0, "character": 5}
        }}]),
    );
    fixture.click_code(cx);
    fixture.press(cx, &ctrl("home"));
    fixture.press(cx, "shift-f12");
    assert_eq!(fixture.label(cx, "find-title"), "greet: 1 use in 1 file");
    assert!(!has(&fixture, cx, "replace-found"));
}

#[gpui_kit::test]
fn a_long_search_says_how_far_it_is_and_can_be_stopped(cx: &mut TestAppContext) {
    let fixture = open_program(cx);
    open_find(&fixture, cx);
    type_text(&fixture, cx, "supply");
    // The background does not run before the test waits for it, so the search is under way until then.
    fixture.with(cx, |window, cx| window.press("enter", cx));
    assert!(!has(&fixture, cx, "stop-search"));
    fixture.with(cx, |_, cx| fixture.ide.update(cx, |ide, cx| ide.tell_progress(cx)));
    let title = fixture.label(cx, "find-title");
    assert_eq!(title, "Searching: looked in 0 files so far");
    fixture.with(cx, |window, cx| window.click("stop-search", cx));
    cx.run_until_parked();
    let title = fixture.label(cx, "find-title");
    assert!(title.contains("The search was stopped; there may be more"), "{title}");
    assert!(!has(&fixture, cx, "stop-search"));
    assert!(!replace_button(&fixture, cx).1);
}

#[gpui_kit::test]
fn a_new_search_ends_the_one_before_it(cx: &mut TestAppContext) {
    let fixture = open_program(cx);
    open_find(&fixture, cx);
    type_text(&fixture, cx, "supply");
    fixture.with(cx, |window, cx| window.press("enter", cx));
    fixture.with(cx, |window, cx| {
        window.press(&ctrl("a"), cx);
        window.input("sea", cx);
    });
    fixture.with(cx, |window, cx| window.press("enter", cx));
    cx.run_until_parked();
    let title = fixture.label(cx, "find-title");
    assert!(title.starts_with("sea: 1 match"), "{title}");
}

#[gpui_kit::test]
fn a_list_ends_at_2000_lines_and_cannot_be_replaced(cx: &mut TestAppContext) {
    let fixture = open_program(cx);
    fixture.write("cws/many.txt", "e\n".repeat(2500));
    let title = find(&fixture, cx, "e");
    assert!(
        title.ends_with(". Only the first 2000 lines are listed; there may be more"),
        "{title}"
    );
    assert!(!replace_button(&fixture, cx).1);
    assert_eq!(fixture.label(cx, "replace-why"), "The search is not complete");
}

// Replacing.

/// Opens a program with `Suply` seven times in three files, two of them in one line and one file open.
fn open_misspelled(cx: &mut TestAppContext) -> Fixture {
    let fixture = Fixture::open(cx);
    fixture.write("cws/army.bm", "Suply = 1: PRINT Suply\nSuply = 2\n");
    fixture.write("cws/navy.bm", "PRINT Suply\r\nPRINT Suply\r\n");
    fixture.open_file(cx, "cws/cws.bas", "Suply = 3\nPRINT Suply\n");
    fixture
}

#[gpui_kit::test]
fn replace_changes_three_files_and_undo_takes_it_back(cx: &mut TestAppContext) {
    let fixture = open_misspelled(cx);
    find(&fixture, cx, "Suply");
    assert_eq!(replace_button(&fixture, cx), ("Replace 7 in 3 files".into(), true));
    replace(&fixture, cx, "Supply");
    let status = fixture.label(cx, "status");
    assert_eq!(status, "Replaced 7 matches in 3 files, not saved yet");
    assert_eq!(fixture.files(cx), "[cws.bas*] army.bm* navy.bm*");
    assert!(rows(&fixture, cx).is_empty());
    assert_eq!(fixture.code(cx), "Supply = 3\nPRINT Supply\n");
    assert_eq!(on_disk(&fixture, "cws/army.bm"), b"Suply = 1: PRINT Suply\nSuply = 2\n");
    open_file(&fixture, cx, "cws/army.bm");
    assert_eq!(fixture.code(cx), "Supply = 1: PRINT Supply\nSupply = 2\n");
    fixture.click_code(cx);
    fixture.press(cx, &ctrl("z"));
    assert_eq!(fixture.code(cx), "Suply = 1: PRINT Suply\nSuply = 2\n");
    assert_eq!(fixture.files(cx), "cws.bas* [army.bm] navy.bm*");
    // The line ends of a file stay as they were.
    open_file(&fixture, cx, "cws/navy.bm");
    fixture.press(cx, SAVE);
    assert_eq!(on_disk(&fixture, "cws/navy.bm"), b"PRINT Supply\r\nPRINT Supply\r\n");
}

#[gpui_kit::test]
fn an_empty_new_text_deletes_the_matches(cx: &mut TestAppContext) {
    let fixture = open_misspelled(cx);
    find(&fixture, cx, "Suply");
    replace(&fixture, cx, "");
    assert_eq!(fixture.code(cx), " = 3\nPRINT \n");
    fixture.click_code(cx);
    fixture.press(cx, &ctrl("z"));
    assert_eq!(fixture.code(cx), "Suply = 3\nPRINT Suply\n");
}

#[gpui_kit::test]
fn undo_keeps_what_was_typed_before_the_replacement(cx: &mut TestAppContext) {
    let fixture = open_misspelled(cx);
    fixture.type_first(cx, "' mine\n");
    find(&fixture, cx, "Suply");
    replace(&fixture, cx, "Supply");
    assert_eq!(fixture.code(cx), "' mine\nSupply = 3\nPRINT Supply\n");
    fixture.click_code(cx);
    fixture.press(cx, &ctrl("z"));
    assert_eq!(fixture.code(cx), "' mine\nSuply = 3\nPRINT Suply\n");
}

#[gpui_kit::test]
fn the_new_text_is_put_in_as_typed(cx: &mut TestAppContext) {
    let fixture = open_misspelled(cx);
    find(&fixture, cx, "Suply");
    replace(&fixture, cx, "$1Suply\\n");
    assert_eq!(fixture.code(cx), "$1Suply\\n = 3\nPRINT $1Suply\\n\n");
}

#[gpui_kit::test]
fn a_match_that_is_the_new_text_already_is_not_counted(cx: &mut TestAppContext) {
    let fixture = open_program(cx);
    find(&fixture, cx, "supply");
    replace(&fixture, cx, "Supply");
    let status = fixture.label(cx, "status");
    assert_eq!(status, "Replaced 3 matches in 2 files, not saved yet");
    assert_eq!(fixture.files(cx), "[cws.bas] navy.bm* readme.txt*");
    find(&fixture, cx, "supply");
    replace(&fixture, cx, "Supply");
    assert_eq!(fixture.label(cx, "status"), "Every match is `Supply` already");
}

/// Checks that Replace changed nothing, opened nothing, and says this.
fn assert_refused(fixture: &Fixture, cx: &mut TestAppContext, files: &str, why: &str) {
    let trouble = fixture.label(cx, "find-trouble");
    assert!(trouble.starts_with("Nothing was replaced: "), "{trouble}");
    assert!(trouble.contains(why), "{trouble}");
    assert_eq!(fixture.files(cx), files);
}

#[gpui_kit::test]
fn a_file_changed_in_its_tab_stops_the_replacement(cx: &mut TestAppContext) {
    let fixture = open_misspelled(cx);
    find(&fixture, cx, "Suply");
    fixture.type_first(cx, "\n");
    replace(&fixture, cx, "Supply");
    let why = "cws.bas was changed since the search; search again";
    assert_refused(&fixture, cx, "[cws.bas*]", why);
    assert_eq!(fixture.code(cx), "\nSuply = 3\nPRINT Suply\n");
}

#[gpui_kit::test]
fn a_file_changed_on_disk_stops_the_replacement(cx: &mut TestAppContext) {
    let fixture = open_misspelled(cx);
    find(&fixture, cx, "Suply");
    fixture.write("cws/navy.bm", "PRINT Suply\n");
    replace(&fixture, cx, "Supply");
    let why = "navy.bm was changed since the search; search again";
    assert_refused(&fixture, cx, "[cws.bas]", why);
}

#[gpui_kit::test]
fn a_file_deleted_meanwhile_stops_the_replacement(cx: &mut TestAppContext) {
    let fixture = open_misspelled(cx);
    find(&fixture, cx, "Suply");
    std::fs::remove_file(fixture.scratch.0.join("cws/navy.bm")).unwrap();
    replace(&fixture, cx, "Supply");
    assert_refused(&fixture, cx, "[cws.bas]", "navy.bm could not be read: it was not found");
}

#[gpui_kit::test]
fn a_file_that_became_binary_stops_the_replacement(cx: &mut TestAppContext) {
    let fixture = open_misspelled(cx);
    find(&fixture, cx, "Suply");
    fixture.write("cws/navy.bm", "PRINT Suply\0PRINT Suply\n");
    replace(&fixture, cx, "Supply");
    assert_refused(&fixture, cx, "[cws.bas]", "navy.bm");
}

/// The text of an open file is in the window, so the file on disk does not matter.
#[gpui_kit::test]
fn an_open_file_deleted_on_disk_is_replaced_in_the_window(cx: &mut TestAppContext) {
    let fixture = open_misspelled(cx);
    std::fs::remove_file(fixture.scratch.0.join("cws/cws.bas")).unwrap();
    find(&fixture, cx, "Suply");
    replace(&fixture, cx, "Supply");
    assert_eq!(fixture.code(cx), "Supply = 3\nPRINT Supply\n");
}

#[gpui_kit::test]
fn a_file_in_code_page_437_keeps_its_other_bytes(cx: &mut TestAppContext) {
    let fixture = open_program(cx);
    fixture.write("cws/box.bas", b"PRINT \"\xC9\xCD\xBB\"\r\nPRINT \"\x81\xFE\"\r\n");
    assert!(find(&fixture, cx, "╔═╗").starts_with("╔═╗: 1 match in 1 file"));
    replace(&fixture, cx, "║");
    open_file(&fixture, cx, "cws/box.bas");
    fixture.press(cx, SAVE);
    assert_eq!(
        on_disk(&fixture, "cws/box.bas"),
        b"PRINT \"\xBA\"\r\nPRINT \"\x81\xFE\"\r\n"
    );
}

#[gpui_kit::test]
fn a_binary_file_is_neither_found_nor_changed(cx: &mut TestAppContext) {
    let fixture = open_program(cx);
    find(&fixture, cx, "supply");
    replace(&fixture, cx, "x");
    assert_eq!(on_disk(&fixture, "cws/title.png"), b"Supply\0");
    assert!(!fixture.files(cx).contains("title.png"));
}

#[gpui_kit::test]
fn more_than_50_files_are_not_replaced(cx: &mut TestAppContext) {
    let fixture = open_misspelled(cx);
    for n in 0..50 {
        fixture.write(&format!("cws/more/{n}.bm"), "Suply\n");
    }
    find(&fixture, cx, "Suply");
    assert_eq!(replace_button(&fixture, cx), ("Replace 57 in 53 files".into(), false));
    let why = fixture.label(cx, "replace-why");
    assert_eq!(why, "Replace changes up to 50 files at once");
}

#[gpui_kit::test]
fn a_changed_box_or_choice_asks_for_a_new_search(cx: &mut TestAppContext) {
    let fixture = open_misspelled(cx);
    find(&fixture, cx, "Suply");
    click(&fixture, cx, "match-case");
    assert!(!replace_button(&fixture, cx).1);
    let why = fixture.label(cx, "replace-why");
    assert_eq!(why, "The text or a choice was changed: search again");
    click(&fixture, cx, "match-case");
    assert!(replace_button(&fixture, cx).1);
    open_find(&fixture, cx);
    type_text(&fixture, cx, "Supl");
    assert!(!replace_button(&fixture, cx).1);
}

#[gpui_kit::test]
fn replace_works_after_going_to_a_result(cx: &mut TestAppContext) {
    let fixture = open_misspelled(cx);
    find(&fixture, cx, "Suply");
    click(&fixture, cx, ("use", 0usize));
    assert_eq!(fixture.files(cx), "cws.bas [army.bm]");
    replace(&fixture, cx, "Supply");
    assert_eq!(fixture.files(cx), "cws.bas* [army.bm*] navy.bm*");
}

#[gpui_kit::test]
fn a_new_search_ends_a_replacement_that_has_not_begun(cx: &mut TestAppContext) {
    let fixture = open_misspelled(cx);
    find(&fixture, cx, "Suply");
    // The files are read in the background, which runs only once the test waits.
    fixture.with(cx, |window, cx| window.click("replace-found", cx));
    let text = fixture.with(cx, |_, cx| fixture.ide.read(cx).find_text(cx));
    assert_eq!(text, "Suply");
    fixture.with(cx, |window, cx| window.press(&ctrl("shift-f"), cx));
    fixture.with(cx, |window, cx| window.press("enter", cx));
    cx.run_until_parked();
    assert_eq!(fixture.files(cx), "[cws.bas]");
    assert_eq!(replace_button(&fixture, cx), ("Replace 7 in 3 files".into(), true));
}

/// Whether a line of the code is in view, counted from 1.
fn is_in_view(fixture: &Fixture, cx: &mut TestAppContext, line: usize) -> bool {
    fixture.with(cx, |_, cx| {
        fixture.ide.read(cx).editor().read(cx).row_bounds(line - 1).is_some()
    })
}

/// A file that Replace opened behind the others was never drawn when a result in it is clicked.
#[gpui_kit::test]
fn a_result_in_a_file_that_replace_opened_comes_into_view(cx: &mut TestAppContext) {
    let fixture = open_misspelled(cx);
    fixture.write("cws/long.bm", "\n".repeat(149) + "Suply = 9\n");
    find(&fixture, cx, "Suply");
    replace(&fixture, cx, "Supply");
    find(&fixture, cx, "Supply = 9");
    click(&fixture, cx, ("use", 0usize));
    assert_eq!(fixture.cursor(cx), (150, 1));
    assert!(is_in_view(&fixture, cx, 150));
}

/// Nor was one of the last session that is behind the others.
#[gpui_kit::test]
fn a_result_in_a_file_of_the_last_session_comes_into_view(cx: &mut TestAppContext) {
    let fixture = open_misspelled(cx);
    fixture.open_file(cx, "cws/long.bm", "\n".repeat(149) + "Suply = 9\n");
    open_file(&fixture, cx, "cws/cws.bas");
    let fixture = fixture.restart(cx);
    assert_eq!(fixture.files(cx), "[cws.bas] long.bm");
    find(&fixture, cx, "Suply = 9");
    click(&fixture, cx, ("use", 0usize));
    assert_eq!(fixture.cursor(cx), (150, 1));
    assert!(is_in_view(&fixture, cx, 150));
}

/// The program declares its include files' encoding, which a search of closed files does not know.
#[gpui_kit::test]
fn a_file_that_opens_in_another_encoding_stops_the_replacement(cx: &mut TestAppContext) {
    let scratch = Scratch::new();
    let (client, server) = StandIn::client();
    let fixture = Fixture::open_in(cx, scratch, Some(client));
    fixture.write("cws/box.bm", "PRINT \"é\"\n");
    fixture.open_file(cx, "cws/cws.bas", "PRINT 1\n");
    server.answer(
        "qb64rust/declaredEncoding",
        json!({"encoding": "cp437", "by": "settings"}),
    );
    assert!(find(&fixture, cx, "é").starts_with("é: 1 match in 1 file"));
    replace(&fixture, cx, "e");
    assert_refused(&fixture, cx, "[cws.bas]", "box.bm opens in another encoding");
}
