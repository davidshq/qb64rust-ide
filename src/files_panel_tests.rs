//! Tests of the Files panel and its folder, in the whole window (OpenSpec change `files-and-search`, groups 2 and 3).

use std::path::Path;

use gpui_kit::TestAppContext;
use gpui_kit::test::TestWindowExt;
use serde_json::json;

use crate::compiler::Built;
use crate::folder::Locked;
use crate::lsp_client::{StandIn, file_uri};
use crate::window_tests::{Fixture, SAVE, Scratch};

/// Ctrl, or Cmd on macOS, with Shift and a key.
fn ctrl_shift(key: &str) -> String {
    let modifier = if cfg!(target_os = "macos") { "cmd" } else { "ctrl" };
    format!("{modifier}-shift-{key}")
}

/// Presses the key of the Files panel.
fn show_files(fixture: &Fixture, cx: &mut TestAppContext) {
    fixture.press(cx, &ctrl_shift("e"));
}

/// Writes a program of several folders under `cws`, without opening it.
fn write_program(folder: &Path) {
    for (name, text) in [
        ("cws.bas", "'$INCLUDE: 'commands/army.bm'\n"),
        ("title.png", "\0"),
        ("commands/army.bm", "SUB army\nEND SUB\n"),
        ("commands/navy.bm", "SUB navy\nEND SUB\n"),
        ("draw/map.bm", "SUB map\nEND SUB\n"),
        ("tests/rules_test.bas", "PRINT 2\n"),
        (".git/HEAD", ""),
    ] {
        let path = folder.join("cws").join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
}

/// Opens the window with a program of several folders on disk, and nothing open.
fn open_program(cx: &mut TestAppContext) -> Fixture {
    let scratch = Scratch::new();
    write_program(&scratch.0);
    Fixture::open_in(cx, scratch, None)
}

/// Opens a file of the scratch folder from the File menu, as it is on disk.
fn open_file(fixture: &Fixture, cx: &mut TestAppContext, name: &str) {
    fixture.dialogs.answer(fixture.scratch.0.join(name));
    fixture.choose(cx, "File", "Open…");
}

/// Chooses Open Folder and this folder of the scratch folder.
fn open_folder(fixture: &Fixture, cx: &mut TestAppContext, name: &str) {
    fixture.dialogs.answer(fixture.scratch.0.join(name));
    fixture.choose(cx, "File", "Open Folder…");
}

/// What the rows of the tree say, from the top.
fn rows(fixture: &Fixture, cx: &mut TestAppContext) -> Vec<String> {
    cx.run_until_parked();
    fixture.with(cx, |window, _| {
        let files = window.within("files");
        (0usize..)
            .map_while(|ix| files.try_find(("file", ix)))
            .filter_map(|row| row.label().map(str::to_string))
            .collect()
    })
}

/// The index of the row that says this.
fn row(fixture: &Fixture, cx: &mut TestAppContext, says: &str) -> usize {
    let rows = rows(fixture, cx);
    let found = rows.iter().position(|row| row == says);
    found.unwrap_or_else(|| panic!("no row {says} in {rows:?}"))
}

/// Clicks the row that says this.
fn click(fixture: &Fixture, cx: &mut TestAppContext, says: &str) {
    let ix = row(fixture, cx, says);
    fixture.with(cx, |window, cx| window.within("files").click(("file", ix), cx));
    cx.run_until_parked();
}

/// Right-clicks the row that says this.
fn right_click(fixture: &Fixture, cx: &mut TestAppContext, says: &str) {
    let ix = row(fixture, cx, says);
    fixture.with(cx, |window, cx| window.within("files").right_click(("file", ix), cx));
    cx.run_until_parked();
}

/// Chooses an item of the menu that is open.
fn choose(fixture: &Fixture, cx: &mut TestAppContext, item: &str) {
    let items = fixture.menu_items(cx);
    let ix = items.iter().position(|found| found == item);
    let ix = ix.unwrap_or_else(|| panic!("no item {item} in {items:?}"));
    fixture.with(cx, |window, cx| window.within("popup-menu").click(ix, cx));
    cx.run_until_parked();
}

/// The name of the folder that the panel shows.
fn folder(fixture: &Fixture, cx: &mut TestAppContext) -> String {
    cx.run_until_parked();
    fixture.label(cx, "folder-name")
}

/// Whether the window has an element with this id.
fn has(fixture: &Fixture, cx: &mut TestAppContext, id: &'static str) -> bool {
    fixture.with(cx, |window, _| window.try_find(id).is_some())
}

/// Comes back to the window from another program.
fn come_back(fixture: &Fixture, cx: &mut TestAppContext) {
    fixture.with(cx, |window, cx| {
        fixture.ide.update(cx, |ide, cx| ide.look_at_disks(window, cx));
    });
    cx.run_until_parked();
}

// The folder.

#[gpui_kit::test]
fn a_program_of_several_folders_is_shown_as_a_tree(cx: &mut TestAppContext) {
    let fixture = open_program(cx);
    open_file(&fixture, cx, "cws/cws.bas");
    assert_eq!(fixture.label(cx, "left-panel"), "Files", "it is open from the start");
    assert_eq!(folder(&fixture, cx), "cws");
    assert_eq!(
        rows(&fixture, cx),
        ["commands", "draw", "tests", "cws.bas, in front", "title.png"]
    );
}

#[gpui_kit::test]
fn a_folder_opens_and_closes_with_a_click(cx: &mut TestAppContext) {
    let fixture = open_program(cx);
    open_file(&fixture, cx, "cws/cws.bas");
    show_files(&fixture, cx);
    click(&fixture, cx, "commands");
    assert_eq!(rows(&fixture, cx)[..4], ["commands", "army.bm", "navy.bm", "draw"]);
    click(&fixture, cx, "commands");
    assert_eq!(rows(&fixture, cx)[..2], ["commands", "draw"]);
}

#[gpui_kit::test]
fn a_folder_that_cannot_be_read_says_so(cx: &mut TestAppContext) {
    let fixture = open_program(cx);
    let locked = Locked::new(fixture.scratch.0.join("cws").join("locked"));
    open_file(&fixture, cx, "cws/cws.bas");
    show_files(&fixture, cx);
    click(&fixture, cx, "locked");
    let ix = row(&fixture, cx, "locked");
    let says = rows(&fixture, cx)[ix + 1].clone();
    assert!(says.starts_with("locked could not be read: "), "{says}");
    assert!(says.len() > "locked could not be read: ".len());
    drop(locked);
}

/// The server names the program of an include file after the panel is open.
#[gpui_kit::test]
fn the_folder_is_the_one_of_the_program_once_it_is_known(cx: &mut TestAppContext) {
    let scratch = Scratch::new();
    write_program(&scratch.0);
    let (client, server) = StandIn::client();
    let fixture = Fixture::open_in(cx, scratch, Some(client));
    open_file(&fixture, cx, "cws/commands/army.bm");
    show_files(&fixture, cx);
    assert_eq!(folder(&fixture, cx), "commands");
    assert_eq!(rows(&fixture, cx), ["army.bm, in front", "navy.bm"]);
    let cws = fixture.scratch.0.join("cws");
    server.notify(
        "qb64rust/program",
        json!({
            "uri": file_uri(&cws.join("commands").join("army.bm")),
            "program": file_uri(&cws.join("cws.bas")),
            "source": "disk",
        }),
    );
    assert_eq!(folder(&fixture, cx), "cws");
    // The file in front is still marked, in its folder.
    assert_eq!(rows(&fixture, cx)[..3], ["commands", "army.bm, in front", "navy.bm"]);
}

#[gpui_kit::test]
fn the_folder_follows_only_a_program_elsewhere(cx: &mut TestAppContext) {
    let fixture = open_program(cx);
    fixture.write("other/chess.bas", "PRINT 3\n");
    open_file(&fixture, cx, "cws/cws.bas");
    show_files(&fixture, cx);
    open_file(&fixture, cx, "cws/tests/rules_test.bas");
    assert_eq!(folder(&fixture, cx), "cws");
    open_file(&fixture, cx, "other/chess.bas");
    assert_eq!(folder(&fixture, cx), "other");
    assert_eq!(rows(&fixture, cx), ["chess.bas, in front"]);
    // A program never saved is nowhere yet, and the scratch program is the IDE's own.
    fixture.choose(cx, "File", "New");
    assert_eq!(folder(&fixture, cx), "other");
    fixture.choose(cx, "File", "Scratch Program");
    assert_eq!(folder(&fixture, cx), "other");
    assert_eq!(rows(&fixture, cx), ["chess.bas"]);
}

#[gpui_kit::test]
fn a_new_program_has_no_folder_yet(cx: &mut TestAppContext) {
    let fixture = open_program(cx);
    show_files(&fixture, cx);
    assert!(has(&fixture, cx, "no-folder"));
    fixture.dialogs.answer(fixture.scratch.0.join("cws"));
    fixture.with(cx, |window, cx| window.click("open-folder", cx));
    assert_eq!(folder(&fixture, cx), "cws");
    assert_eq!(fixture.files(cx), "[Untitled]");
}

#[gpui_kit::test]
fn an_opened_folder_stays_until_it_is_closed(cx: &mut TestAppContext) {
    let fixture = open_program(cx);
    fixture.write("games/readme.txt", "\n");
    open_file(&fixture, cx, "cws/cws.bas");
    open_folder(&fixture, cx, "games");
    assert_eq!(fixture.label(cx, "left-panel"), "Files");
    assert_eq!(folder(&fixture, cx), "games");
    assert_eq!(rows(&fixture, cx), ["readme.txt"]);
    assert_eq!(fixture.files(cx), "[cws.bas]");
    open_file(&fixture, cx, "cws/tests/rules_test.bas");
    assert_eq!(folder(&fixture, cx), "games");
    fixture.choose(cx, "File", "Close Folder");
    assert_eq!(folder(&fixture, cx), "cws");
    assert_eq!(fixture.files(cx), "cws.bas [rules_test.bas]");
}

#[gpui_kit::test]
fn the_menus_hold_the_commands_of_a_folder(cx: &mut TestAppContext) {
    let fixture = open_program(cx);
    let is_off = |fixture: &Fixture, cx: &mut TestAppContext| {
        fixture.open_menu(cx, "File");
        let items = fixture.menu_items(cx);
        assert!(items.contains(&"Open Folder…".to_string()), "{items:?}");
        let off = fixture.with(cx, |window, _| {
            let menu = window.within("popup-menu");
            let mut items = (0usize..).map_while(|ix| menu.try_find(ix));
            items
                .find(|item| item.label() == Some("Close Folder"))
                .unwrap()
                .disabled()
        });
        fixture.press(cx, "escape");
        off == Some(true)
    };
    assert!(is_off(&fixture, cx));
    open_folder(&fixture, cx, "cws");
    assert!(!is_off(&fixture, cx));
    fixture.press(cx, "escape");
    fixture.choose(cx, "View", "Files");
    assert_eq!(fixture.label(cx, "left-panel"), "Files");
}

/// The library cuts a menu of more than 20 rows, its lines counted, and its last items are then out of sight.
#[gpui_kit::test]
fn no_menu_is_too_long_to_show_whole(_: &mut TestAppContext) {
    for menu in crate::menus::app_menus(&crate::menus::MenuState::default()) {
        assert!(menu.items.len() <= 20, "{}: {}", menu.name, menu.items.len());
    }
}

/// Cancelling the question for a folder changes nothing.
#[gpui_kit::test]
fn no_folder_chosen_changes_nothing(cx: &mut TestAppContext) {
    let fixture = open_program(cx);
    fixture.choose(cx, "File", "Open Folder…");
    assert!(has(&fixture, cx, "no-folder"));
}

/// A start opens the panel, unless it was closed when the IDE was.
#[gpui_kit::test]
fn a_closed_panel_stays_closed_at_the_next_start(cx: &mut TestAppContext) {
    let fixture = open_program(cx);
    open_file(&fixture, cx, "cws/cws.bas");
    fixture.with(cx, |window, cx| window.click("close-left", cx));
    let fixture = fixture.restart(cx);
    assert!(!has(&fixture, cx, "left-panel"));
    // Another tab of the panel does not come back in its place.
    fixture.press(cx, &ctrl_shift("o"));
    let fixture = fixture.restart(cx);
    assert_eq!(fixture.label(cx, "left-panel"), "Files");
    assert_eq!(folder(&fixture, cx), "cws");
}

#[gpui_kit::test]
fn an_opened_folder_comes_back_at_the_next_start(cx: &mut TestAppContext) {
    let fixture = open_program(cx);
    fixture.write("games/readme.txt", "\n");
    open_folder(&fixture, cx, "games");
    let fixture = fixture.restart(cx);
    assert!(!fixture.label(cx, "status").contains("gone"));
    show_files(&fixture, cx);
    assert_eq!(folder(&fixture, cx), "games");
    // And closed it stays closed.
    fixture.choose(cx, "File", "Close Folder");
    let fixture = fixture.restart(cx);
    show_files(&fixture, cx);
    assert!(has(&fixture, cx, "no-folder"));
}

#[gpui_kit::test]
fn an_opened_folder_that_is_gone_is_said(cx: &mut TestAppContext) {
    let fixture = open_program(cx);
    fixture.write("games/readme.txt", "\n");
    open_file(&fixture, cx, "cws/cws.bas");
    open_folder(&fixture, cx, "games");
    let fixture = fixture.restart_after(cx, |scratch| {
        std::fs::remove_dir_all(scratch.join("games")).unwrap();
    });
    assert_eq!(fixture.files(cx), "[cws.bas]");
    assert_eq!(fixture.label(cx, "status"), "The folder games is gone");
    show_files(&fixture, cx);
    assert_eq!(folder(&fixture, cx), "cws");
}

// The tree.

#[gpui_kit::test]
fn the_panel_is_a_tab_beside_subs(cx: &mut TestAppContext) {
    let fixture = open_program(cx);
    open_file(&fixture, cx, "cws/cws.bas");
    fixture.press(cx, &ctrl_shift("o"));
    assert_eq!(fixture.label(cx, "left-panel"), "SUBs");
    show_files(&fixture, cx);
    assert_eq!(fixture.label(cx, "left-panel"), "Files");
    // A click on the tab beside it goes back, and Files comes back with a click too.
    for (ix, tab) in [(1usize, "SUBs"), (0, "Files")] {
        fixture.with(cx, |window, cx| {
            window.within("left-tabs").within("tabs-inner").click(ix, cx);
        });
        cx.run_until_parked();
        assert_eq!(fixture.label(cx, "left-panel"), tab);
    }
    assert_eq!(rows(&fixture, cx).len(), 5);
}

#[gpui_kit::test]
fn a_click_opens_a_file(cx: &mut TestAppContext) {
    let fixture = open_program(cx);
    open_file(&fixture, cx, "cws/cws.bas");
    show_files(&fixture, cx);
    click(&fixture, cx, "commands");
    click(&fixture, cx, "army.bm");
    assert_eq!(fixture.files(cx), "cws.bas [army.bm]");
    assert_eq!(fixture.label(cx, "left-panel"), "Files", "the panel stays open");
    fixture.press(cx, "alt-left");
    assert_eq!(fixture.files(cx), "[cws.bas] army.bm");
    // One that is no text says so, and changes nothing.
    click(&fixture, cx, "title.png");
    assert_eq!(fixture.files(cx), "[cws.bas] army.bm");
    assert_eq!(fixture.label(cx, "status"), "title.png is not a text file");
}

#[gpui_kit::test]
fn a_file_opens_from_the_keyboard(cx: &mut TestAppContext) {
    let fixture = open_program(cx);
    open_file(&fixture, cx, "cws/cws.bas");
    show_files(&fixture, cx);
    // The file in front is chosen at first. The arrow goes round to the first row, which Enter opens and closes.
    for key in ["down", "down", "enter"] {
        fixture.press(cx, key);
    }
    assert_eq!(rows(&fixture, cx)[..3], ["commands", "army.bm", "navy.bm"]);
    fixture.press(cx, "enter");
    assert_eq!(rows(&fixture, cx)[..2], ["commands", "draw"]);
    for key in ["right", "down"] {
        fixture.press(cx, key);
    }
    fixture.press(cx, "enter");
    assert_eq!(fixture.files(cx), "cws.bas [army.bm]");
    fixture.with(cx, |window, cx| window.input("x", cx));
    cx.run_until_parked();
    assert_eq!(fixture.code(cx), "xSUB army\nEND SUB\n");
    // Left closes the folder it is in the keys of, and Esc closes the panel.
    show_files(&fixture, cx);
    for key in ["up", "left"] {
        fixture.press(cx, key);
    }
    assert_eq!(rows(&fixture, cx)[..2], ["commands", "draw"]);
    fixture.press(cx, "escape");
    assert!(!has(&fixture, cx, "left-panel"));
}

#[gpui_kit::test]
fn the_file_in_front_is_marked_where_it_is(cx: &mut TestAppContext) {
    let fixture = open_program(cx);
    // Closed at first, so that no folder is opened for a file that was in front before.
    fixture.with(cx, |window, cx| window.click("close-left", cx));
    open_file(&fixture, cx, "cws/cws.bas");
    open_file(&fixture, cx, "cws/commands/army.bm");
    fixture.press(cx, "ctrl-tab");
    show_files(&fixture, cx);
    assert_eq!(rows(&fixture, cx)[..2], ["commands", "draw"]);
    fixture.press(cx, "ctrl-tab");
    assert_eq!(
        rows(&fixture, cx)[..4],
        ["commands", "army.bm, in front", "navy.bm", "draw"]
    );
    // The user may close that folder all the same, and it stays closed until they go elsewhere.
    click(&fixture, cx, "commands");
    come_back(&fixture, cx);
    assert_eq!(rows(&fixture, cx)[..2], ["commands", "draw"]);
}

/// In a folder of many files, the row of the one in front is brought into view.
#[gpui_kit::test]
fn the_file_in_front_is_brought_into_view(cx: &mut TestAppContext) {
    let fixture = open_program(cx);
    for n in 0..200 {
        fixture.write(&format!("cws/data/{n:03}.txt"), "\n");
    }
    open_file(&fixture, cx, "cws/data/150.txt");
    open_folder(&fixture, cx, "cws");
    cx.run_until_parked();
    fixture.with(cx, |_, _| ());
    fixture.with(cx, |window, _| {
        let files = window.within("files");
        let seen = (0usize..210).filter_map(|ix| files.try_find(("file", ix)));
        let row = seen.into_iter().find(|row| row.label() == Some("150.txt, in front"));
        assert!(row.is_some_and(|row| row.visible()));
    });
}

// The disk.

#[gpui_kit::test]
fn the_panel_follows_the_disk(cx: &mut TestAppContext) {
    let fixture = open_program(cx);
    open_file(&fixture, cx, "cws/cws.bas");
    show_files(&fixture, cx);
    click(&fixture, cx, "commands");
    fixture.write("cws/new.bm", "\n");
    fixture.write("cws/commands/scout.bm", "\n");
    std::fs::remove_file(fixture.scratch.0.join("cws/commands/navy.bm")).unwrap();
    come_back(&fixture, cx);
    assert_eq!(
        rows(&fixture, cx),
        [
            "commands",
            "army.bm",
            "scout.bm",
            "draw",
            "tests",
            "cws.bas, in front",
            "new.bm",
            "title.png"
        ]
    );
}

#[gpui_kit::test]
fn a_save_and_a_build_show_their_files(cx: &mut TestAppContext) {
    let fixture = open_program(cx);
    open_file(&fixture, cx, "cws/cws.bas");
    show_files(&fixture, cx);
    fixture.choose(cx, "File", "New");
    fixture.type_first(cx, "PRINT 4\n");
    fixture.dialogs.answer(fixture.scratch.0.join("cws").join("turn.bm"));
    fixture.press(cx, SAVE);
    assert!(rows(&fixture, cx).contains(&"turn.bm, in front".to_string()));
    // The build ends with no program, so that none is started here.
    fixture.write("cws/cws.exe", "");
    let built = Built {
        executable: None,
        messages: Vec::new(),
        output: String::new(),
    };
    fixture.with(cx, |window, cx| {
        fixture.ide.update(cx, |ide, cx| ide.finish_build(built, window, cx));
    });
    assert!(rows(&fixture, cx).contains(&"cws.exe".to_string()));
}

// The menus of the rows.

#[gpui_kit::test]
fn a_right_click_opens_a_file_or_shows_it_in_the_explorer(cx: &mut TestAppContext) {
    let fixture = open_program(cx);
    open_file(&fixture, cx, "cws/cws.bas");
    show_files(&fixture, cx);
    let cws = fixture.scratch.0.join("cws");
    right_click(&fixture, cx, "title.png");
    assert_eq!(fixture.menu_items(cx), ["Open", "Show in Explorer"]);
    choose(&fixture, cx, "Show in Explorer");
    assert_eq!(fixture.dialogs.explored(), [cws.join("title.png")]);
    right_click(&fixture, cx, "commands");
    choose(&fixture, cx, "Show in Explorer");
    assert_eq!(fixture.dialogs.explored()[1], cws.join("commands"));
    click(&fixture, cx, "commands");
    right_click(&fixture, cx, "navy.bm");
    choose(&fixture, cx, "Open");
    assert_eq!(fixture.files(cx), "cws.bas [navy.bm]");
}

/// A folder that is open in a closed one is read with it.
#[gpui_kit::test]
fn a_folder_opened_again_shows_what_is_new_in_the_folders_open_in_it(cx: &mut TestAppContext) {
    let fixture = open_program(cx);
    fixture.write("cws/commands/sub/a.bm", "\n");
    open_file(&fixture, cx, "cws/cws.bas");
    show_files(&fixture, cx);
    click(&fixture, cx, "commands");
    click(&fixture, cx, "sub");
    click(&fixture, cx, "commands");
    fixture.write("cws/commands/sub/b.bm", "\n");
    come_back(&fixture, cx);
    click(&fixture, cx, "commands");
    assert_eq!(rows(&fixture, cx)[..4], ["commands", "sub", "a.bm", "b.bm"]);
}

/// Another program may delete a folder and make it again, as a change of the Git branch does.
#[gpui_kit::test]
fn an_open_folder_that_is_made_again_shows_its_new_files(cx: &mut TestAppContext) {
    let fixture = open_program(cx);
    open_file(&fixture, cx, "cws/cws.bas");
    show_files(&fixture, cx);
    click(&fixture, cx, "commands");
    let commands = fixture.scratch.0.join("cws/commands");
    std::fs::remove_dir_all(&commands).unwrap();
    come_back(&fixture, cx);
    assert_eq!(rows(&fixture, cx)[0], "draw");
    fixture.write("cws/commands/other.bm", "\n");
    come_back(&fixture, cx);
    assert_eq!(rows(&fixture, cx)[..3], ["commands", "other.bm", "draw"]);
}

#[gpui_kit::test]
fn escape_closes_the_panel_also_with_no_folder(cx: &mut TestAppContext) {
    let fixture = open_program(cx);
    fixture.click_code(cx);
    show_files(&fixture, cx);
    assert!(has(&fixture, cx, "no-folder"));
    fixture.press(cx, "escape");
    assert!(!has(&fixture, cx, "left-panel"));
    // Close Folder takes away the tree that has the keys.
    open_folder(&fixture, cx, "cws");
    assert_eq!(folder(&fixture, cx), "cws");
    fixture.choose(cx, "File", "Close Folder");
    assert!(has(&fixture, cx, "no-folder"));
    fixture.press(cx, "escape");
    assert!(!has(&fixture, cx, "left-panel"));
}

/// The key also brings the file in front back into view when the panel is open already.
#[gpui_kit::test]
fn the_key_shows_the_file_in_front_again(cx: &mut TestAppContext) {
    let fixture = open_program(cx);
    open_file(&fixture, cx, "cws/cws.bas");
    show_files(&fixture, cx);
    click(&fixture, cx, "commands");
    click(&fixture, cx, "army.bm");
    click(&fixture, cx, "commands");
    assert_eq!(rows(&fixture, cx)[..2], ["commands", "draw"]);
    show_files(&fixture, cx);
    assert_eq!(rows(&fixture, cx)[..2], ["commands", "army.bm, in front"]);
}

#[gpui_kit::test]
fn open_in_the_menu_of_a_file_gives_its_code_the_keys(cx: &mut TestAppContext) {
    let fixture = open_program(cx);
    open_file(&fixture, cx, "cws/cws.bas");
    show_files(&fixture, cx);
    click(&fixture, cx, "commands");
    right_click(&fixture, cx, "navy.bm");
    choose(&fixture, cx, "Open");
    fixture.with(cx, |window, cx| window.input("x", cx));
    cx.run_until_parked();
    assert_eq!(fixture.code(cx), "xSUB navy\nEND SUB\n");
}
