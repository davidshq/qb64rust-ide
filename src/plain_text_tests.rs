//! Tests of files that are not BASIC, in the whole window (OpenSpec change `files-and-search`, group 1).

use std::path::PathBuf;
use std::sync::Arc;

use gpui_kit::TestAppContext;
use gpui_kit::component::input::{GoToDefinition, ToggleCodeActions};
use gpui_kit::test::TestWindowExt;
use serde_json::json;

use crate::lsp_client::{StandIn, file_uri};
use crate::menus::{ConvertToCp437, ConvertToUtf8};
use crate::window_tests::{Fixture, SAVE, Scratch};

/// A settings file.
const TOML: &str = "[format]\nkeywords = \"upper\"\n";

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

/// The names of the files that the server was told of, without those of new programs.
fn told(server: &StandIn, method: &str) -> Vec<String> {
    let sent = server.sent(method);
    let uris = sent.iter().filter_map(|m| m["textDocument"]["uri"].as_str());
    uris.filter_map(|uri| uri.rsplit('/').next())
        .filter(|name| !name.starts_with("untitled"))
        .map(str::to_string)
        .collect()
}

/// Whether the editor in front has BASIC's language.
fn has_basic_colors(fixture: &Fixture, cx: &mut TestAppContext) -> bool {
    let name = cx.update(|cx| fixture.ide.read(cx).editor().read(cx).language_name());
    name.as_ref() == crate::highlight::LANGUAGE
}

/// Sends an action to the code, for a command whose menu the test support does not open.
fn send(fixture: &Fixture, cx: &mut TestAppContext, action: impl gpui_kit::Action) {
    fixture.click_code(cx);
    fixture.with(cx, |window, cx| window.dispatch_action(Box::new(action), cx));
    cx.run_until_parked();
}

/// Chooses Save As and this name.
fn save_as(fixture: &Fixture, cx: &mut TestAppContext, name: &str) -> PathBuf {
    let path = fixture.scratch.0.join(name);
    fixture.dialogs.answer(path.clone());
    fixture.choose(cx, "File", "Save As…");
    path
}

#[gpui_kit::test]
fn the_settings_file_is_plain_text(cx: &mut TestAppContext) {
    let (fixture, server) = open(cx);
    let path = fixture.open_file(cx, "qb64rust.toml", TOML);
    assert_eq!(fixture.files(cx), "[qb64rust.toml]");
    assert!(!has_basic_colors(&fixture, cx));
    fixture.type_first(cx, "[\"'(");
    assert_eq!(fixture.code(cx), format!("[\"'({TOML}"), "no pair is closed");
    fixture.press(cx, SAVE);
    // Errors that a server sends for it all the same are not shown.
    let error = json!({
        "range": { "start": { "line": 0, "character": 0 }, "end": { "line": 0, "character": 1 } },
        "severity": 1,
        "message": "expected a statement",
    });
    server.notify(
        "textDocument/publishDiagnostics",
        json!({ "uri": file_uri(&path), "diagnostics": [error] }),
    );
    cx.run_until_parked();
    assert_eq!(fixture.label(cx, "status"), "");
    fixture.press(cx, "ctrl-w");
    for method in [
        "textDocument/didOpen",
        "textDocument/didChange",
        "textDocument/didSave",
        "textDocument/didClose",
    ] {
        assert!(
            told(&server, method).is_empty(),
            "{method}: {:?}",
            told(&server, method)
        );
    }
    let asked = server.sent("qb64rust/declaredEncoding");
    let about_it = asked
        .iter()
        .filter(|m| m["uri"].as_str().is_some_and(|uri| uri.contains("toml")));
    assert_eq!(about_it.count(), 0);
}

#[gpui_kit::test]
fn an_accent_in_the_settings_file_is_utf_8(cx: &mut TestAppContext) {
    let (fixture, server) = open(cx);
    // What a program's settings declare is for its BASIC files.
    server.answer(
        "qb64rust/declaredEncoding",
        json!({ "encoding": "cp437", "by": "settings" }),
    );
    let path = fixture.open_file(cx, "qb64rust.toml", "a = 1\n");
    assert_eq!(fixture.label(cx, "encoding"), "UTF-8");
    fixture.type_first(cx, "é");
    fixture.press(cx, SAVE);
    assert_eq!(std::fs::read(&path).unwrap(), b"\xC3\xA9a = 1\n");

    let old = fixture.open_file(cx, "old.txt", b"\x82\n");
    assert_eq!(fixture.label(cx, "encoding"), "Code page 437");
    fixture.type_first(cx, "é");
    fixture.press(cx, SAVE);
    assert_eq!(std::fs::read(old).unwrap(), b"\x82\x82\n");
}

#[gpui_kit::test]
fn plain_text_comes_back_as_utf_8(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    fixture.open_file(cx, "notes.txt", "one\n");
    let fixture = fixture.restart(cx);
    assert_eq!(fixture.files(cx), "[notes.txt]");
    assert_eq!(fixture.label(cx, "encoding"), "UTF-8");
    // Another program changes it while it is open, and it is still UTF-8.
    fixture.write("notes.txt", "one and two\n");
    let ide = fixture.ide.clone();
    fixture.with(cx, |window, cx| ide.update(cx, |ide, cx| ide.look_at_disks(window, cx)));
    cx.run_until_parked();
    assert_eq!(fixture.code(cx), "one and two\n");
    assert_eq!(fixture.label(cx, "encoding"), "UTF-8");
}

#[gpui_kit::test]
fn text_saved_as_a_program_becomes_one(cx: &mut TestAppContext) {
    let (fixture, server) = open(cx);
    let old = fixture.open_file(cx, "notes.txt", "PRINT 1\nPRINT 2\n");
    fixture.type_first(cx, "X");
    fixture.press(cx, "down");
    assert_eq!(fixture.cursor(cx), (2, 2));
    let new = save_as(&fixture, cx, "notes.bas");
    assert_eq!(fixture.files(cx), "[notes.bas]");
    assert!(has_basic_colors(&fixture, cx));
    assert_eq!(fixture.cursor(cx), (2, 2));
    assert_eq!(told(&server, "textDocument/didOpen"), ["notes.bas"]);
    let error = json!({
        "range": { "start": { "line": 0, "character": 0 }, "end": { "line": 0, "character": 1 } },
        "severity": 1,
        "message": "expected a statement",
    });
    server.notify(
        "textDocument/publishDiagnostics",
        json!({ "uri": file_uri(&new), "diagnostics": [error] }),
    );
    cx.run_until_parked();
    assert_eq!(fixture.label(cx, "status"), "Line 1: expected a statement");
    assert_eq!(std::fs::read_to_string(old).unwrap(), "PRINT 1\nPRINT 2\n");
    fixture.press(cx, &ctrl("z"));
    assert_eq!(
        fixture.code(cx),
        "XPRINT 1\nPRINT 2\n",
        "Undo does not reach past the save"
    );
    // The tab still takes in what is typed.
    fixture.with(cx, |window, cx| window.input("Y", cx));
    cx.run_until_parked();
    assert_eq!(fixture.code(cx), "XPRINT 1\nPYRINT 2\n");
    assert_eq!(fixture.files(cx), "[notes.bas*]");
}

#[gpui_kit::test]
fn a_program_saved_as_text_becomes_text(cx: &mut TestAppContext) {
    let (fixture, server) = open(cx);
    fixture.press(cx, &ctrl("n"));
    fixture.type_first(cx, "PRINT 1\n");
    let path = save_as(&fixture, cx, "notes.txt");
    assert!(!has_basic_colors(&fixture, cx));
    assert_eq!(fixture.files(cx).matches("notes.txt").count(), 1);
    assert!(told(&server, "textDocument/didOpen").is_empty());
    // It is no new program any more, which would get a line that declares its encoding.
    fixture.type_first(cx, "é");
    assert_eq!(fixture.code(cx), "éPRINT 1\n");
    fixture.press(cx, SAVE);
    let saved = std::fs::read_to_string(path).unwrap();
    assert_eq!(saved.lines().collect::<Vec<_>>(), ["éPRINT 1"]);
}

#[gpui_kit::test]
fn an_unsaved_program_saved_as_text_at_its_close_is_closed(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    fixture.open_file(cx, "game.bas", "PRINT 1\n");
    fixture.press(cx, &ctrl("n"));
    fixture.type_first(cx, "one");
    fixture.dialogs.answer_close(crate::setup::CloseAnswer::Save);
    fixture.dialogs.answer(fixture.scratch.0.join("notes.txt"));
    fixture.press(cx, "ctrl-w");
    assert_eq!(fixture.files(cx), "[game.bas]");
}

#[gpui_kit::test]
fn commands_for_basic_leave_plain_text_alone(cx: &mut TestAppContext) {
    let (fixture, server) = open(cx);
    fixture.open_file(cx, "qb64rust.toml", TOML);
    let status = |fixture: &Fixture, cx: &mut TestAppContext| fixture.label(cx, "status");
    let says = "qb64rust.toml is not BASIC";
    for (menu, item) in [
        ("Edit", "Comment or Uncomment"),
        ("Edit", "Rename…"),
        ("Edit", "Quick Fix…"),
        ("Edit", "Format This File"),
        ("Edit", "Parameter Hint"),
        ("Search", "Find All Uses"),
        ("Debug", "Breakpoint on This Line"),
        ("Debug", "Watch This Name"),
    ] {
        // A key and its Undo clear the status line.
        fixture.type_first(cx, "x");
        fixture.press(cx, "backspace");
        assert_eq!(status(&fixture, cx), "", "before {item}");
        fixture.choose(cx, menu, item);
        assert_eq!(status(&fixture, cx), says, "{item}");
        assert_eq!(fixture.code(cx), TOML, "{item}");
    }
    for (name, key) in [
        ("comment", ctrl("/")),
        ("uses", "shift-f12".into()),
        ("breakpoint", "f9".into()),
        ("run to the cursor", ctrl("f10")),
        ("quick fix", ctrl(".")),
    ] {
        fixture.type_first(cx, "x");
        fixture.press(cx, "backspace");
        fixture.press(cx, &key);
        assert_eq!(status(&fixture, cx), says, "{name}");
        assert_eq!(fixture.code(cx), TOML, "{name}");
    }
    fixture.type_first(cx, "x");
    fixture.press(cx, "backspace");
    send(&fixture, cx, GoToDefinition);
    assert_eq!(status(&fixture, cx), says);
    send(&fixture, cx, ToggleCodeActions);
    for method in [
        "textDocument/references",
        "textDocument/codeAction",
        "textDocument/formatting",
    ] {
        assert!(server.sent(method).is_empty(), "{method}");
    }
    let breakpoints = cx.update(|cx| fixture.ide.read(cx).has_breakpoints());
    assert!(!breakpoints);
}

#[gpui_kit::test]
fn a_conversion_adds_no_line_to_plain_text(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    let path = fixture.open_file(cx, "notes.txt", "é\n");
    send(&fixture, cx, ConvertToCp437);
    assert_eq!(fixture.code(cx), "é\n");
    assert_eq!(fixture.label(cx, "encoding"), "Code page 437");
    fixture.press(cx, SAVE);
    assert_eq!(std::fs::read(&path).unwrap(), b"\x82\n");
    send(&fixture, cx, ConvertToUtf8);
    fixture.press(cx, SAVE);
    assert_eq!(std::fs::read(&path).unwrap(), "é\n".as_bytes());
}

#[gpui_kit::test]
fn plain_text_is_not_run(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    let compiler = fixture.scratch.0.join("no-compiler");
    fixture.ide.update(cx, |ide, _| ide.set_compiler(compiler));
    // The menus are made again after the next frame.
    fixture.with(cx, |_, _| ());
    cx.run_until_parked();
    fixture.open_file(cx, "README.md", "# Game\n");
    for key in ["f5".to_string(), ctrl("f5"), ctrl("shift-b"), ctrl("f7")] {
        fixture.type_first(cx, "x");
        fixture.press(cx, "backspace");
        fixture.press(cx, &key);
        assert_eq!(fixture.label(cx, "status"), "README.md is not a program", "{key}");
        assert!(cx.update(|cx| fixture.ide.read(cx).built().is_none()), "{key}");
    }
}

#[gpui_kit::test]
fn a_picture_does_not_open(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    fixture.open_file(cx, "game.bas", "PRINT 1\n");
    fixture.open_file(cx, "title.png", b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR");
    assert_eq!(fixture.files(cx), "[game.bas]");
    assert_eq!(fixture.label(cx, "status"), "title.png is not a text file");
}

/// Makes a file of 500 MB of which nothing is written. It is sparse, so that it takes no room on the disk.
fn write_large(path: &std::path::Path) {
    let file = std::fs::File::create(path).unwrap();
    #[cfg(windows)]
    {
        // Elsewhere a file is sparse by itself.
        let flag = std::process::Command::new("fsutil")
            .args(["sparse", "setflag"])
            .arg(path)
            .output();
        assert!(flag.unwrap().status.success());
    }
    file.set_len(500 * 1024 * 1024).unwrap();
}

#[gpui_kit::test]
fn a_very_large_file_does_not_open(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    fixture.open_file(cx, "game.bas", "PRINT 1\n");
    let path = fixture.scratch.0.join("trace.log");
    write_large(&path);
    fixture.dialogs.answer(path);
    fixture.choose(cx, "File", "Open…");
    assert_eq!(fixture.files(cx), "[game.bas]");
    // It holds zeros only, so this also shows that its size was asked first.
    assert_eq!(
        fixture.label(cx, "status"),
        "trace.log has 500 MB; the IDE opens files up to 50 MB"
    );
}

/// The other ways of opening a file: the command line, the last session and a rename.
#[gpui_kit::test]
fn no_way_opens_a_file_that_is_not_text(cx: &mut TestAppContext) {
    let scratch = Scratch::new();
    let picture = scratch.0.join("title.png");
    std::fs::write(&picture, b"\x89PNG\0").unwrap();
    let fixture = Fixture::open_named(cx, scratch, None, vec![picture], None);
    assert!(!fixture.files(cx).contains("title.png"));
    assert!(fixture.label(cx, "status").contains("title.png is not a text file"));

    fixture.open_file(cx, "game.bas", "PRINT 1\n");
    fixture.open_file(cx, "data.txt", "1\n");
    let fixture = fixture.restart_after(cx, |folder| {
        std::fs::write(folder.join("data.txt"), b"1\0").unwrap();
    });
    assert_eq!(fixture.files(cx), "[game.bas]");
    assert!(fixture.label(cx, "status").contains("data.txt is not a text file"));

    let (client, server) = StandIn::client();
    let fixture = fixture.restart_with(cx, client);
    let edit = json!({ "range": {
        "start": { "line": 0, "character": 0 }, "end": { "line": 0, "character": 1 },
    }, "newText": "b" });
    let data = file_uri(&fixture.scratch.0.join("data.txt"));
    server.answer("textDocument/prepareRename", edit["range"].clone());
    server.answer("textDocument/rename", json!({ "changes": { data: [edit] } }));
    fixture.click_code(cx);
    fixture.press(cx, "f2");
    fixture.with(cx, |window, cx| window.input("b", cx));
    fixture.press(cx, "enter");
    assert_eq!(fixture.label(cx, "rename"), "data.txt is not a text file");
    assert_eq!(fixture.files(cx), "[game.bas]");
}

/// The server reads an include file with another ending from the disk, so its places are not those of unsaved text.
#[gpui_kit::test]
fn a_rename_waits_for_plain_text_to_be_saved(cx: &mut TestAppContext) {
    let (fixture, server) = open(cx);
    fixture.open_file(cx, "lib.txt", "greet\n");
    fixture.type_first(cx, "' new\n");
    fixture.open_file(cx, "game.bas", "greet\n");
    let range = json!({ "start": { "line": 0, "character": 0 }, "end": { "line": 0, "character": 5 } });
    let edit = json!({ "range": range, "newText": "hello" });
    let uri = |name: &str| file_uri(&fixture.scratch.0.join(name));
    server.answer("textDocument/prepareRename", range.clone());
    server.answer(
        "textDocument/rename",
        json!({ "changes": { uri("lib.txt"): [edit], uri("game.bas"): [edit] } }),
    );
    fixture.click_code(cx);
    fixture.press(cx, "f2");
    fixture.with(cx, |window, cx| window.input("hello", cx));
    fixture.press(cx, "enter");
    assert_eq!(
        fixture.label(cx, "rename"),
        "lib.txt has unsaved changes; save it first"
    );
    assert_eq!(fixture.files(cx), "lib.txt* [game.bas]", "neither is changed");
}

/// They could not be removed there, since F9 leaves plain text alone.
#[gpui_kit::test]
fn a_program_saved_as_text_loses_its_breakpoints(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    fixture.type_first(cx, "PRINT 1\n");
    fixture.press(cx, "f9");
    assert!(cx.update(|cx| fixture.ide.read(cx).has_breakpoints()));
    save_as(&fixture, cx, "notes.txt");
    assert_eq!(fixture.files(cx), "[notes.txt]");
    assert!(!cx.update(|cx| fixture.ide.read(cx).has_breakpoints()));
}

/// A program can include a file of any name, and the server does not say which plain text a program holds.
#[gpui_kit::test]
fn a_build_saves_plain_text_in_the_folder_of_the_program(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    let compiler = fixture.scratch.0.join("no-compiler");
    fixture.ide.update(cx, |ide, _| ide.set_compiler(compiler));
    fixture.with(cx, |_, _| ());
    cx.run_until_parked();
    fixture.open_file(cx, "elsewhere.txt", "a\n");
    fixture.type_first(cx, "X");
    let included = fixture.open_file(cx, "game/parts/lib.txt", "PRINT 1\n");
    fixture.type_first(cx, "X");
    fixture.open_file(cx, "game/game.bas", "'$INCLUDE: 'parts/lib.txt'\n");
    assert_eq!(fixture.files(cx), "elsewhere.txt* lib.txt* [game.bas]");
    fixture.press(cx, &ctrl("f5"));
    assert_eq!(fixture.files(cx), "elsewhere.txt* lib.txt [game.bas]");
    assert_eq!(std::fs::read(included).unwrap(), b"XPRINT 1\n");
}

/// Comes back to the window from another program.
fn come_back(fixture: &Fixture, cx: &mut TestAppContext) {
    fixture.with(cx, |window, cx| {
        fixture.ide.update(cx, |ide, cx| ide.look_at_disks(window, cx));
    });
    cx.run_until_parked();
}

#[gpui_kit::test]
fn an_open_file_that_is_no_longer_text_keeps_its_text(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    fixture.open_file(cx, "data.txt", "one\n");
    let binary = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR";
    let path = fixture.write("data.txt", binary);
    come_back(&fixture, cx);
    assert_eq!(fixture.code(cx), "one\n");
    assert_eq!(fixture.files(cx), "[data.txt*]", "only the tab holds it");
    assert_eq!(
        fixture.label(cx, "status"),
        "Another program changed data.txt, which keeps its text here: data.txt is not a text file"
    );
    fixture.type_first(cx, "X");
    fixture.press(cx, SAVE);
    assert_eq!(
        fixture.label(cx, "status"),
        "data.txt was not saved: another program changed it, and now data.txt is not a text file"
    );
    assert_eq!(std::fs::read(&path).unwrap(), binary, "it is not written over");
    // Once it is text again, the user chooses as after any change on both sides.
    fixture.write("data.txt", "three\n");
    come_back(&fixture, cx);
    assert!(fixture.label(cx, "disk-changed").contains("data.txt"));
}

#[gpui_kit::test]
fn unsaved_text_comes_back_over_a_file_that_is_no_longer_text(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    fixture.open_file(cx, "data.txt", "one\n");
    fixture.type_first(cx, "X");
    let binary = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR";
    let fixture = fixture.restart_after(cx, |folder| std::fs::write(folder.join("data.txt"), binary).unwrap());
    assert_eq!(fixture.files(cx), "[data.txt*]");
    assert_eq!(fixture.code(cx), "Xone\n");
    let asks = fixture.with(cx, |window, _| window.try_find("disk-changed").is_some());
    assert!(!asks, "the file is not offered");
    fixture.press(cx, SAVE);
    assert_eq!(
        fixture.label(cx, "status"),
        "data.txt was not saved: another program changed it, and now data.txt is not a text file"
    );
    assert_eq!(std::fs::read(fixture.scratch.0.join("data.txt")).unwrap(), binary);
}

/// The file came back as it was, so there is nothing to save.
#[gpui_kit::test]
fn a_file_that_is_text_again_is_not_marked_unsaved(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    fixture.open_file(cx, "data.txt", "one\n");
    fixture.write("data.txt", b"\0\0");
    come_back(&fixture, cx);
    assert_eq!(fixture.files(cx), "[data.txt*]");
    fixture.write("data.txt", "four\n");
    come_back(&fixture, cx);
    assert_eq!(fixture.files(cx), "[data.txt]");
    assert_eq!(fixture.code(cx), "four\n");
}

#[gpui_kit::test]
fn an_open_file_that_grew_very_large_keeps_its_text(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    let path = fixture.open_file(cx, "trace.log", "one\n");
    write_large(&path);
    come_back(&fixture, cx);
    assert_eq!(fixture.code(cx), "one\n");
    assert_eq!(
        fixture.label(cx, "status"),
        "Another program changed trace.log, which keeps its text here: trace.log has 500 MB; the IDE opens files up to 50 MB"
    );
}

/// Closes the window with unsaved text in `data.txt`, and starts again after `between` changed the file.
fn restart_with_unsaved_text(cx: &mut TestAppContext, between: impl FnOnce(&std::path::Path)) -> Fixture {
    let fixture = Fixture::open(cx);
    fixture.open_file(cx, "data.txt", "one\n");
    fixture.type_first(cx, "X");
    let fixture = fixture.restart_after(cx, |folder| between(&folder.join("data.txt")));
    assert_eq!(fixture.code(cx), "Xone\n");
    assert_eq!(fixture.files(cx), "[data.txt*]");
    fixture
}

/// Unsaved text of the last session is never replaced unasked, whatever was in the place of its file meanwhile.
#[gpui_kit::test]
fn unsaved_text_of_the_last_session_is_not_replaced_unasked(cx: &mut TestAppContext) {
    let gone = |path: &std::path::Path| std::fs::remove_file(path).unwrap();
    let binary = |path: &std::path::Path| std::fs::write(path, b"\0\0").unwrap();
    for between in [&gone as &dyn Fn(&std::path::Path), &binary] {
        let fixture = restart_with_unsaved_text(cx, between);
        fixture.write("data.txt", "three\n");
        come_back(&fixture, cx);
        assert_eq!(fixture.code(cx), "Xone\n");
        assert!(fixture.label(cx, "disk-changed").contains("data.txt"));
        // Keep mine, and Save writes it.
        fixture.with(cx, |window, cx| window.click("keep-mine", cx));
        assert_eq!(fixture.files(cx), "[data.txt*]");
        fixture.press(cx, SAVE);
        assert_eq!(fixture.files(cx), "[data.txt]");
        assert_eq!(std::fs::read(fixture.scratch.0.join("data.txt")).unwrap(), b"Xone\n");
    }
}

/// The file is again as it was last saved, so the text is unsaved as before, with no question.
#[gpui_kit::test]
fn unsaved_text_of_the_last_session_stays_unsaved_when_its_file_comes_back(cx: &mut TestAppContext) {
    let fixture = restart_with_unsaved_text(cx, |path| std::fs::remove_file(path).unwrap());
    fixture.write("data.txt", "one\n");
    come_back(&fixture, cx);
    assert_eq!(fixture.files(cx), "[data.txt*]");
    assert!(!fixture.with(cx, |window, _| window.try_find("disk-changed").is_some()));
    fixture.press(cx, SAVE);
    assert_eq!(fixture.files(cx), "[data.txt]");
    assert_eq!(std::fs::read(fixture.scratch.0.join("data.txt")).unwrap(), b"Xone\n");
}

/// A program can write to a file that is open beside it, and the user can delete one on purpose.
#[gpui_kit::test]
fn a_build_leaves_plain_text_alone_that_the_user_did_not_change(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    let compiler = fixture.scratch.0.join("no-compiler");
    fixture.ide.update(cx, |ide, _| ide.set_compiler(compiler));
    fixture.with(cx, |_, _| ());
    cx.run_until_parked();
    let out = fixture.open_file(cx, "out.txt", "one\n");
    let readme = fixture.open_file(cx, "README.md", "# Game\n");
    fixture.open_file(cx, "game.bas", "PRINT 1\n");
    std::fs::write(&out, b"\0\0").unwrap();
    std::fs::remove_file(&readme).unwrap();
    come_back(&fixture, cx);
    assert_eq!(fixture.files(cx), "out.txt* README.md* [game.bas]");
    // The text of `game.bas` is written, so the build went on.
    fixture.type_first(cx, "X");
    fixture.press(cx, &ctrl("f5"));
    let status = fixture.label(cx, "status");
    assert!(!status.contains("was not saved"), "status: {status}");
    assert_eq!(fixture.files(cx), "out.txt* README.md* [game.bas]");
    assert!(!readme.exists(), "it is not written again");
    // The same after a restart: their text is not the user's change then either.
    let fixture = fixture.restart(cx);
    let compiler = fixture.scratch.0.join("no-compiler");
    fixture.ide.update(cx, |ide, _| ide.set_compiler(compiler));
    fixture.with(cx, |_, _| ());
    cx.run_until_parked();
    fixture.press(cx, &ctrl("f5"));
    let status = fixture.label(cx, "status");
    assert!(!status.contains("was not saved"), "status: {status}");
    assert!(!fixture.scratch.0.join("README.md").exists());
}

/// Text that the user did change may be in the program, so a build without it would mislead.
#[gpui_kit::test]
fn a_build_stops_for_changed_plain_text_that_cannot_be_saved(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    let compiler = fixture.scratch.0.join("no-compiler");
    fixture.ide.update(cx, |ide, _| ide.set_compiler(compiler));
    fixture.with(cx, |_, _| ());
    cx.run_until_parked();
    let path = fixture.open_file(cx, "lib.txt", "PRINT 1\n");
    fixture.type_first(cx, "X");
    fixture.open_file(cx, "game.bas", "'$INCLUDE: 'lib.txt'\n");
    std::fs::write(&path, b"\0\0").unwrap();
    fixture.press(cx, &ctrl("f5"));
    assert_eq!(
        fixture.label(cx, "status"),
        "lib.txt was not saved: another program changed it, and now lib.txt is not a text file"
    );
}
