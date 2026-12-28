//! Tests of the window as it checks, builds and runs programs. They follow the scenarios of the OpenSpec change
//! `run-commands`, on the fixture of `window_tests.rs`. The program that runs is the system's own shell, which reads
//! commands from its console, so no compiler is needed.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use gpui_kit::TestAppContext;
use gpui_kit::test::TestWindowExt;
use serde_json::json;

use crate::compiler::Built;
use crate::files::Encoding;
use crate::lsp_client::StandIn;
use crate::window_tests::Fixture;

/// A console program of the system.
pub fn shell() -> PathBuf {
    if cfg!(windows) {
        PathBuf::from(std::env::var_os("ComSpec").expect("ComSpec is set"))
    } else {
        "/bin/sh".into()
    }
}

/// Gives the window the result of a build whose program is the shell, as if the compiler had just ended.
fn run_shell(fixture: &Fixture, cx: &mut TestAppContext) {
    let built = Built {
        executable: Some(shell()),
        messages: Vec::new(),
        output: "built\n".into(),
    };
    fixture.with(cx, |window, cx| {
        fixture.ide.update(cx, |ide, cx| ide.finish_build(built, window, cx));
    });
    cx.run_until_parked();
}

/// The text of the Output tab.
pub fn output(fixture: &Fixture, cx: &mut TestAppContext) -> String {
    cx.update(|cx| fixture.ide.read(cx).output_text(cx))
}

/// Lets time pass until `done` holds. The program is a real one, so real time passes too.
pub fn wait(fixture: &Fixture, cx: &mut TestAppContext, done: impl Fn(&Fixture, &mut TestAppContext) -> bool) {
    let started = Instant::now();
    while !done(fixture, cx) {
        assert!(
            started.elapsed() < Duration::from_secs(30),
            "status: {}, output: {}",
            fixture.label(cx, "status"),
            output(fixture, cx)
        );
        std::thread::sleep(Duration::from_millis(5));
        cx.executor().advance_clock(Duration::from_millis(50));
        cx.run_until_parked();
    }
}

/// Types a line where the keys go, and presses Enter.
pub fn type_line(fixture: &Fixture, cx: &mut TestAppContext, line: &str) {
    fixture.with(cx, |window, cx| window.input(line, cx));
    fixture.press(cx, "enter");
}

/// Whether the element with this id is drawn.
pub fn shown(fixture: &Fixture, cx: &mut TestAppContext, id: &'static str) -> bool {
    fixture.with(cx, |window, _| window.try_find(id).is_some())
}

/// Gives the keys to the box under the Output tab. Only on Windows does it have them from the start.
pub fn click_box(fixture: &Fixture, cx: &mut TestAppContext) {
    if !cfg!(windows) {
        fixture.choose(cx, "View", "Output");
    }
    let id = cx.update(|cx| fixture.ide.read(cx).program_box().entity_id());
    fixture.with(cx, |window, cx| window.click(("input", id), cx));
}

/// A compiler that prints what it was given and succeeds, writing nothing.
pub fn echoing_compiler(fixture: &Fixture, cx: &mut TestAppContext) {
    let path = if cfg!(windows) {
        fixture.write("fake.cmd", "@echo off\r\necho got %*\r\n")
    } else {
        fixture.write("fake.sh", "#!/bin/sh\necho got \"$@\"\n")
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    fixture.ide.update(cx, |ide, _| ide.set_compiler(path));
    // The menus are made again after the next frame.
    fixture.with(cx, |_, _| ());
    cx.run_until_parked();
}

/// The file's bytes, empty when there is none.
fn bytes(path: &Path) -> Vec<u8> {
    std::fs::read(path).unwrap_or_default()
}

// The program's console.

#[gpui_kit::test]
fn a_console_program_talks_in_the_output_tab(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    run_shell(&fixture, cx);
    if cfg!(windows) {
        assert!(shown(&fixture, cx, "program-input"), "the tab opens at the start");
    } else {
        // Nothing says that it has a console before it prints.
        click_box(&fixture, cx);
    }
    type_line(&fixture, cx, "echo one two");
    wait(&fixture, cx, |fixture, cx| {
        output(fixture, cx).lines().any(|line| line == "one two")
    });
    assert!(
        output(&fixture, cx).starts_with("built\n\n"),
        "it comes after the build's text"
    );

    let code = fixture.code(cx);
    type_line(&fixture, cx, "exit 3");
    wait(&fixture, cx, |fixture, cx| !shown(fixture, cx, "program-input"));
    let status = fixture.label(cx, "status");
    assert!(status.ends_with("ended with exit code 3"), "status: {status}");
    assert!(output(&fixture, cx).contains("one two"), "its text stays");
    assert_eq!(fixture.code(cx), code, "what was typed went to the program");
    fixture.with(cx, |window, cx| window.input("X", cx));
    assert_ne!(fixture.code(cx), code, "the keys are back in the code");
}

#[gpui_kit::test]
fn stop_ends_the_program(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    assert!(!shown(&fixture, cx, "stop"));
    run_shell(&fixture, cx);
    assert!(shown(&fixture, cx, "stop"));
    fixture.press(cx, "shift-f5");
    let status = fixture.label(cx, "status");
    assert!(status.ends_with("was stopped"), "status: {status}");
    assert!(!shown(&fixture, cx, "stop"));
    assert!(!shown(&fixture, cx, "program-input"));
}

/// A menu that closes gives the keys back to what had them, here the program's box, which is gone by then.
#[gpui_kit::test]
fn the_keys_are_back_in_the_code_after_stop_with_a_menu_open(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    for by_menu in [true, false] {
        run_shell(&fixture, cx);
        click_box(&fixture, cx);
        if by_menu {
            fixture.choose(cx, "Run", "Stop");
        } else {
            fixture.open_menu(cx, "Run");
            fixture.press(cx, "shift-f5");
        }
        assert!(!shown(&fixture, cx, "program-input"));
        let code = fixture.code(cx);
        fixture.with(cx, |window, cx| window.input("X", cx));
        assert_ne!(fixture.code(cx), code, "by the menu: {by_menu}");
    }
}

/// The Output tab shows one console, so a program that starts ends the one before it.
#[gpui_kit::test]
fn a_second_console_program_takes_the_place_of_the_first(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    run_shell(&fixture, cx);
    run_shell(&fixture, cx);
    fixture.press(cx, "shift-f5");
    assert!(!shown(&fixture, cx, "stop"), "there was one program left");
}

#[gpui_kit::test]
fn a_character_the_program_cannot_read_is_not_sent(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    run_shell(&fixture, cx);
    click_box(&fixture, cx);
    type_line(&fixture, cx, "echo 日");
    let status = fixture.label(cx, "status");
    assert!(status.starts_with("`日` was not sent"), "status: {status}");
    assert!(!output(&fixture, cx).contains("echo"));
}

/// New text keeps what the user selected, so that it can be copied while the program prints.
#[gpui_kit::test]
fn new_text_keeps_the_selection(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    run_shell(&fixture, cx);
    click_box(&fixture, cx);
    let area = cx.update(|cx| fixture.ide.read(cx).output_area());
    cx.update(|cx| area.update(cx, |state, cx| state.set_selected_range(0..5, cx)));
    type_line(&fixture, cx, "echo more");
    wait(&fixture, cx, |fixture, cx| {
        output(fixture, cx).lines().any(|line| line == "more")
    });
    assert_eq!(cx.update(|cx| area.read(cx).selected_range()), 0..5);
}

/// The text follows its end, until the user scrolls up to read.
#[gpui_kit::test]
fn the_output_follows_its_end(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    run_shell(&fixture, cx);
    click_box(&fixture, cx);
    let area = cx.update(|cx| fixture.ide.read(cx).output_area());
    for n in 0..40 {
        type_line(&fixture, cx, &format!("echo line{n}"));
    }
    wait(&fixture, cx, |fixture, cx| {
        output(fixture, cx).lines().any(|line| line == "line39")
    });
    let rows = |fixture: &Fixture, cx: &mut TestAppContext| {
        fixture.with(cx, |_, _| ());
        fixture.with(cx, |_, cx| area.read(cx).visible_row_range().unwrap())
    };
    let lines = output(&fixture, cx).split('\n').count();
    assert!(rows(&fixture, cx).end >= lines, "the end is in sight");

    cx.update(|cx| area.update(cx, |state, cx| state.set_scroll_y_f64(0., cx)));
    assert_eq!(rows(&fixture, cx).start, 0);
    type_line(&fixture, cx, "echo last");
    wait(&fixture, cx, |fixture, cx| {
        output(fixture, cx).lines().any(|line| line == "last")
    });
    assert_eq!(rows(&fixture, cx).start, 0, "the place read stays");
}

/// Many lines at once push the end far out of sight, and the box under them goes when the program ends.
#[gpui_kit::test]
fn the_output_follows_a_burst_of_lines(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    run_shell(&fixture, cx);
    click_box(&fixture, cx);
    fixture.write("burst.txt", "line\n".repeat(60));
    let file = fixture.scratch.0.join("burst.txt");
    let print = if cfg!(windows) { "type" } else { "cat" };
    type_line(&fixture, cx, &format!("{print} \"{}\" & exit", file.display()));
    wait(&fixture, cx, |fixture, cx| !shown(fixture, cx, "program-input"));
    fixture.with(cx, |_, _| ());
    let area = cx.update(|cx| fixture.ide.read(cx).output_area());
    let rows = fixture.with(cx, |_, cx| area.read(cx).visible_row_range().unwrap());
    let lines = output(&fixture, cx).split('\n').count();
    assert!(rows.end >= lines, "{rows:?} of {lines} lines are in sight");
}

/// Two changes can come between two frames, and the second must not judge by what the first moved out of sight.
#[gpui_kit::test]
fn the_output_follows_its_end_over_undrawn_changes(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    fixture.choose(cx, "View", "Output");
    fixture.with(cx, |window, cx| {
        for lines in [2, 50, 100] {
            let built = Built {
                executable: None,
                messages: Vec::new(),
                output: "line\n".repeat(lines),
            };
            fixture.ide.update(cx, |ide, cx| ide.finish_build(built, window, cx));
        }
    });
    cx.run_until_parked();
    fixture.with(cx, |_, _| ());
    let area = cx.update(|cx| fixture.ide.read(cx).output_area());
    let rows = fixture.with(cx, |_, cx| area.read(cx).visible_row_range().unwrap());
    assert!(rows.end >= 100, "{rows:?}");
}

// Checking and building.

#[gpui_kit::test]
fn check_builds_nothing_and_says_so(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    let game = fixture.open_file(cx, "game.bas", "PRINT 1\n");
    echoing_compiler(&fixture, cx);
    fixture.type_first(cx, "' new\n");
    fixture.press(cx, if cfg!(target_os = "macos") { "cmd-f7" } else { "ctrl-f7" });
    assert_eq!(fixture.label(cx, "status"), "No errors found");
    assert!(bytes(&game).starts_with(b"' new"), "the changes are saved first");
    let output = output(&fixture, cx);
    assert!(output.contains("-z -w"), "{output}");
    assert!(!shown(&fixture, cx, "stop"), "nothing started");
}

#[gpui_kit::test]
fn build_only_starts_nothing(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    fixture.open_file(cx, "game.bas", "PRINT 1\n");
    echoing_compiler(&fixture, cx);
    fixture.choose(cx, "Run", "Build Only");
    let name = if cfg!(windows) { "game.exe" } else { "game" };
    assert_eq!(fixture.label(cx, "status"), format!("Built {name}"));
    // The fake compiler wrote no program, so Ctrl+F5 shows that it tried to start one.
    fixture.press(cx, "ctrl-f5");
    let status = fixture.label(cx, "status");
    assert!(status.starts_with("The program did not start"), "status: {status}");
}

// The command line.

#[gpui_kit::test]
fn a_program_keeps_its_command_line(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    fixture.open_file(cx, "game.bas", "PRINT COMMAND$\n");
    fixture.choose(cx, "Run", "Command Line…");
    assert_eq!(fixture.label(cx, "command-line"), "Command line of game.bas");
    type_line(&fixture, cx, "/level 3");
    assert!(!shown(&fixture, cx, "command-line"));
    assert_eq!(fixture.label(cx, "run-target"), "game.bas /level 3");

    // Esc changes nothing.
    fixture.choose(cx, "Run", "Command Line…");
    fixture.with(cx, |window, cx| window.input("other", cx));
    fixture.press(cx, "escape");
    assert_eq!(fixture.label(cx, "run-target"), "game.bas /level 3");

    let fixture = fixture.restart(cx);
    assert_eq!(fixture.label(cx, "run-target"), "game.bas /level 3");
    fixture.open_file(cx, "other.bas", "PRINT 1\n");
    assert!(!shown(&fixture, cx, "run-target"), "each program has its own");
}

#[gpui_kit::test]
fn a_first_save_takes_the_command_line_along(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    fixture.choose(cx, "Run", "Command Line…");
    type_line(&fixture, cx, "a b");
    assert_eq!(fixture.label(cx, "run-target"), "Untitled a b");
    fixture.dialogs.answer(fixture.scratch.0.join("named.bas"));
    fixture.press(cx, crate::window_tests::SAVE);
    assert_eq!(fixture.label(cx, "run-target"), "named.bas a b");
}

// The scratch program.

#[gpui_kit::test]
fn the_scratch_program_saves_itself_and_never_asks(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    fixture.choose(cx, "File", "Scratch Program");
    assert_eq!(fixture.files(cx), "[Scratch]");
    fixture.type_first(cx, "PRINT 7");
    cx.executor().advance_clock(Duration::from_secs(2));
    cx.run_until_parked();
    assert_eq!(fixture.files(cx), "[Scratch]", "it is saved");
    let file = fixture.scratch.0.join("data").join("scratch").join("scratch.bas");
    assert_eq!(bytes(&file), b"PRINT 7");

    fixture.type_first(cx, "' ");
    fixture.press(cx, "ctrl-w");
    assert!(fixture.dialogs.closed_names().is_empty(), "closing does not ask");
    assert_eq!(bytes(&file), b"' PRINT 7");
    let recent = crate::session::Recent::new(&fixture.scratch.0.join("data")).list();
    assert!(recent.is_empty(), "{recent:?}");
    fixture.choose(cx, "File", "Scratch Program");
    assert_eq!(fixture.code(cx), "' PRINT 7");
}

/// A change of another program is not written over: the text is then unsaved, as in any file.
#[gpui_kit::test]
fn the_scratch_program_does_not_overwrite_another_programs_change(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    fixture.choose(cx, "File", "Scratch Program");
    let file = fixture.write("data/scratch/scratch.bas", "PRINT \"from elsewhere\"\n");
    fixture.type_first(cx, "PRINT 7");
    cx.executor().advance_clock(Duration::from_secs(2));
    cx.run_until_parked();
    assert_eq!(bytes(&file), b"PRINT \"from elsewhere\"\n");
    assert_eq!(fixture.files(cx), "[Scratch*]");
}

#[gpui_kit::test]
fn save_as_makes_the_scratch_program_a_file_of_its_own(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    fixture.choose(cx, "File", "Scratch Program");
    fixture.type_first(cx, "PRINT 7");
    let kept = fixture.scratch.0.join("kept.bas");
    fixture.dialogs.answer(kept.clone());
    fixture.choose(cx, "File", "Save As…");
    assert_eq!(fixture.files(cx), "[kept.bas]");
    assert_eq!(bytes(&kept), b"PRINT 7");
    fixture.type_first(cx, "X");
    cx.executor().advance_clock(Duration::from_secs(2));
    cx.run_until_parked();
    assert_eq!(fixture.files(cx), "[kept.bas*]", "it no longer saves itself");
}

#[gpui_kit::test]
fn the_server_says_what_a_programs_strings_hold(cx: &mut TestAppContext) {
    let (client, server) = StandIn::client();
    let fixture = Fixture::open_with(cx, Some(client));
    echoing_compiler(&fixture, cx);
    let mut build = |answer: serde_json::Value| {
        server.answer("qb64rust/declaredEncoding", answer);
        fixture.press(cx, "ctrl-f5");
        // The compiler is a real process.
        let started = Instant::now();
        while output(&fixture, cx).is_empty() || fixture.label(cx, "status").contains("Building") {
            assert!(started.elapsed() < Duration::from_secs(30), "the build did not end");
            std::thread::sleep(Duration::from_millis(5));
            cx.run_until_parked();
        }
        cx.update(|cx| fixture.ide.read(cx).strings())
    };
    let utf8 = json!({ "encoding": "utf8", "by": null, "strings": "utf8" });
    assert_eq!(build(utf8), Encoding::Utf8);
    // An older server does not say.
    assert_eq!(build(json!({ "encoding": "utf8", "by": "line" })), Encoding::Cp437);
}
