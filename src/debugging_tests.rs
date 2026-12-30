//! Tests of the window with a program that runs with the debugger. They follow the scenarios of the specs `debug-session`,
//! `breakpoints`, `running` and `window-layout` of the OpenSpec change `debugger`. A stand-in answers in place of the
//! adapter, so no compiler and no debugger is needed.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gpui_kit::component::input::RopeExt as _;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{TestAppContext, point, px};
use serde_json::{Value, json};

use crate::app::First;
use crate::breakpoints_tests::{f9, go_to_line, margin};
use crate::compiler::Built;
use crate::dap_client::StandIn;
use crate::running_tests::{click_box, echoing_compiler, output, shell, shown, type_line, wait};
use crate::window_tests::Fixture;

/// The program: line 3 calls the SUB in the include file.
const GAME: &str =
    "REM the game\nx = 21\nCALL show(x)\nx = x + 1\nPRINT x\nDO\n  y = y + 1\nLOOP UNTIL y = 9\nPRINT y\nEND\n";

/// The include file: its SUB is on lines 2 to 5.
const TURN: &str = "REM turns\nSUB show (n)\n  total = n * 2\n  PRINT total\nEND SUB\n";

/// A window with `game.bas` in front, which includes `turn.bm`, and the stand-ins of the debugger.
pub struct Game {
    pub fixture: Fixture,
    debuggers: Rc<RefCell<Vec<Arc<StandIn>>>>,
    exe: PathBuf,
}

/// The answer to `setBreakpoints` of an adapter that takes each where it is.
fn takes_all(asked: &Value) -> Value {
    let lines = asked["breakpoints"].as_array().unwrap();
    let taken = lines.iter().map(|line| {
        let line = &line["line"];
        json!({ "id": line, "verified": true, "line": line })
    });
    json!({ "breakpoints": taken.collect::<Vec<_>>() })
}

impl Game {
    /// Opens the window. `prepare` says how each debugger answers, beside what every one does.
    pub fn open_with(cx: &mut TestAppContext, prepare: impl Fn(&StandIn) + 'static) -> Self {
        let debuggers: Rc<RefCell<Vec<Arc<StandIn>>>> = Rc::default();
        let given = debuggers.clone();
        let fixture = Fixture::open_debugging(
            cx,
            Rc::new(move || {
                let (client, stand_in) = StandIn::client();
                stand_in.answer("setBreakpoints", |asked| Ok(takes_all(asked)));
                stand_in.answer("threads", |_| {
                    Ok(json!({ "threads": [{ "id": 7, "name": "Program" }] }))
                });
                prepare(&stand_in);
                given.borrow_mut().push(stand_in);
                client
            }),
        );
        let turn = fixture.write("turn.bm", TURN);
        let game = fixture.open_file(cx, "game.bas", GAME);
        let exe = crate::compiler::executable_for(&game);
        let symbols = json!({ "files": [{ "path": game }, { "path": turn }] });
        fixture.write("game.exe.debug.json", symbols.to_string());
        if !cfg!(windows) {
            fixture.write("game.debug.json", symbols.to_string());
        }
        Self {
            fixture,
            debuggers,
            exe,
        }
    }

    /// Opens the window with a debugger that takes everything.
    pub fn open(cx: &mut TestAppContext) -> Self {
        Self::open_with(cx, |_| {})
    }

    /// Starts `exe` with the debugger, as if it had just been built.
    fn start_exe(&self, cx: &mut TestAppContext, exe: PathBuf, first: First) {
        let built = Built {
            executable: Some(exe),
            messages: Vec::new(),
            output: "built\n".into(),
        };
        self.fixture.with(cx, |window, cx| {
            self.fixture
                .ide
                .update(cx, |ide, cx| ide.debug_built(built, first, window, cx));
        });
        cx.run_until_parked();
    }

    /// Starts the program with the debugger, and lets that take the breakpoints.
    pub fn start(&self, cx: &mut TestAppContext) {
        self.start_exe(cx, self.exe.clone(), First::Breakpoint);
        self.event(cx, "initialized", Value::Null);
    }

    /// Starts a program with a console in place of the game, whose files are the game's.
    fn start_console(&self, cx: &mut TestAppContext) {
        self.start_exe(cx, shell(), First::Breakpoint);
        self.event(cx, "initialized", Value::Null);
    }

    /// The debugger of the last start.
    pub fn debugger(&self) -> Arc<StandIn> {
        self.debuggers.borrow().last().expect("a debugger was started").clone()
    }

    /// The debugger sends an event.
    pub fn event(&self, cx: &mut TestAppContext, name: &str, body: Value) {
        self.debugger().event(name, body);
        cx.run_until_parked();
    }

    /// The program stops for `reason` in these frames, each with its name, its file and its line, the innermost first.
    pub fn stop_for(&self, cx: &mut TestAppContext, reason: &str, frames: &[(&str, &str, u32)]) {
        let folder = self.fixture.scratch.0.clone();
        let frames = frames.iter().enumerate().map(|(ix, (name, file, line))| {
            // The main module has a number of its own, by which `with_values` knows it.
            let id = if *name == "Main module" { 200 } else { 100 + ix };
            json!({ "id": id, "name": name, "line": line, "source": { "path": folder.join(file) } })
        });
        let stack = json!({ "stackFrames": frames.collect::<Vec<_>>() });
        self.debugger().answer("stackTrace", move |_| Ok(stack.clone()));
        self.event(cx, "stopped", json!({ "reason": reason, "threadId": 7 }));
    }

    /// The program stops at a line of the main module.
    pub fn stop(&self, cx: &mut TestAppContext, line: u32) {
        self.stop_for(cx, "breakpoint", &[("Main module", "game.bas", line)]);
    }

    /// The program stops in the SUB, called from line 3.
    pub fn stop_in_show(&self, cx: &mut TestAppContext, line: u32) {
        self.stop_for(
            cx,
            "step",
            &[("SUB show", "turn.bm", line), ("Main module", "game.bas", 3)],
        );
    }

    /// The program ends with this code.
    pub fn end(&self, cx: &mut TestAppContext, code: i64) {
        self.event(cx, "exited", json!({ "exitCode": code }));
        self.event(cx, "terminated", json!({}));
        self.wait_a_moment(cx);
    }

    /// Lets a second pass, in which the window looks at the program.
    pub fn wait_a_moment(&self, cx: &mut TestAppContext) {
        for _ in 0..10 {
            cx.executor().advance_clock(Duration::from_millis(100));
            cx.run_until_parked();
        }
    }

    /// Presses a key in the code.
    pub fn press(&self, cx: &mut TestAppContext, key: &str) {
        self.fixture.press(cx, key);
    }

    /// What the status line says.
    pub fn status(&self, cx: &mut TestAppContext) -> String {
        self.fixture.label(cx, "status")
    }

    /// What the margin of the file in front shows.
    pub fn margin(&self, cx: &mut TestAppContext) -> String {
        margin(&self.fixture, cx)
    }

    /// The lines of the breakpoints that the debugger was last told for `file`.
    fn told(&self, file: &str) -> Vec<u64> {
        let sent = self.debugger().sent("setBreakpoints");
        let of_file = |asked: &&Value| asked["source"]["name"] == file;
        let last = sent
            .iter()
            .rev()
            .find(of_file)
            .expect("the file's breakpoints were sent");
        let lines = last["breakpoints"].as_array().unwrap().iter();
        lines.map(|line| line["line"].as_u64().unwrap()).collect()
    }

    /// Those buttons of the toolbar that are drawn.
    fn toolbar(&self, cx: &mut TestAppContext) -> String {
        let buttons = [
            "run", "continue", "step", "into", "out", "pause", "stop", "new", "open", "save", "help",
        ];
        let drawn = buttons.into_iter().filter(|id| shown(&self.fixture, cx, id));
        drawn.collect::<Vec<_>>().join(" ")
    }
}

// A program run with the debugger behaves as without.

#[gpui_kit::test]
fn a_program_that_nothing_stops_runs_to_its_end(cx: &mut TestAppContext) {
    let game = Game::open(cx);
    game.start(cx);
    assert_eq!(game.status(cx), "Running game.exe");
    assert_eq!(game.toolbar(cx), "run pause stop new open save help");
    let launch = &game.debugger().sent("launch")[0];
    assert_eq!(launch["program"], json!(game.exe));
    assert_eq!(launch["console"], "integratedTerminal");
    assert_eq!(launch["stopOnEntry"], false);
    assert_eq!(game.debugger().sent("configurationDone").len(), 1);
    game.end(cx, 0);
    assert_eq!(game.status(cx), "game.exe ended");
    assert_eq!(game.panels(cx), "Files, closed", "as before the run");
    assert_eq!(game.toolbar(cx), "run new open save help");
}

#[gpui_kit::test]
fn the_program_gets_its_command_line_in_words(cx: &mut TestAppContext) {
    let game = Game::open(cx);
    game.fixture.choose(cx, "Run", "Command Line…");
    type_line(&game.fixture, cx, "/level 3 \"a b\"");
    game.start(cx);
    assert_eq!(game.debugger().sent("launch")[0]["args"], json!(["/level", "3", "a b"]));
}

/// What is typed before the debugger has started the program waits for it.
#[gpui_kit::test]
fn typed_lines_reach_the_program_and_its_exit_code_is_shown(cx: &mut TestAppContext) {
    let game = Game::open(cx);
    game.start_console(cx);
    click_box(&game.fixture, cx);
    type_line(&game.fixture, cx, "echo one two");
    game.debugger().run(&[&shell().to_string_lossy()]);
    cx.run_until_parked();
    assert!(game.debugger().ran.lock().unwrap()[0].is_ok(), "its process is told");
    type_line(&game.fixture, cx, "echo three");
    wait(&game.fixture, cx, |fixture, cx| {
        let text = output(fixture, cx);
        ["one two", "three"]
            .iter()
            .all(|line| text.lines().any(|found| found == *line))
    });
    game.end(cx, 3);
    let status = game.status(cx);
    assert!(status.ends_with("ended with exit code 3"), "{status}");
}

// Stop ends the debugged program.

#[gpui_kit::test]
fn stop_ends_a_stopped_program(cx: &mut TestAppContext) {
    let game = Game::open(cx);
    game.start(cx);
    game.stop(cx, 4);
    assert_eq!(game.margin(cx), "4→|");
    game.press(cx, "shift-f5");
    assert_eq!(
        game.debugger().sent("disconnect"),
        [json!({ "terminateDebuggee": true })]
    );
    assert_eq!(game.margin(cx), "");
    assert_eq!(game.status(cx), "game.exe was stopped");
    assert_eq!(game.toolbar(cx), "run new open save help");
}

#[gpui_kit::test]
fn closing_the_ide_ends_the_debugged_program(cx: &mut TestAppContext) {
    let game = Game::open(cx);
    game.start(cx);
    assert!(game.fixture.click_close(cx));
    assert_eq!(game.debugger().sent("disconnect").len(), 1);
}

#[gpui_kit::test]
fn a_new_start_ends_the_one_before(cx: &mut TestAppContext) {
    let game = Game::open(cx);
    game.start(cx);
    game.stop(cx, 4);
    let first = game.debugger();
    game.start(cx);
    assert_eq!(first.sent("disconnect").len(), 1);
    assert_eq!(game.margin(cx), "");
    assert_eq!(game.status(cx), "Running game.exe");
}

// Without the debugger.

#[gpui_kit::test]
fn a_program_runs_without_a_debugger_that_cannot_start(cx: &mut TestAppContext) {
    for command in ["initialize", "launch"] {
        let game = Game::open_with(cx, move |debugger| {
            debugger.answer(command, |_| Err("there is no lldb-dap".into()));
        });
        f9(&game.fixture, cx, 5);
        game.start_exe(cx, shell(), First::Breakpoint);
        assert_eq!(game.margin(cx), "5○", "it stops at none");
        let status = game.status(cx);
        assert!(
            status.ends_with("without the debugger: there is no lldb-dap"),
            "{command}: {status}"
        );
        click_box(&game.fixture, cx);
        type_line(&game.fixture, cx, "echo alive");
        wait(&game.fixture, cx, |fixture, cx| {
            output(fixture, cx).lines().any(|line| line == "alive")
        });
        type_line(&game.fixture, cx, "exit");
        wait(&game.fixture, cx, |fixture, cx| !shown(fixture, cx, "stop"));
        assert!(game.status(cx).ends_with("ended"));
        assert_eq!(game.margin(cx), "5●");
    }
}

#[gpui_kit::test]
fn breakpoints_are_hollow_while_a_program_runs_without_the_debugger(cx: &mut TestAppContext) {
    let game = Game::open(cx);
    f9(&game.fixture, cx, 5);
    // The end of a build made to run, as Ctrl+F5's.
    let built = Built {
        executable: Some(shell()),
        messages: Vec::new(),
        output: String::new(),
    };
    game.fixture.with(cx, |window, cx| {
        game.fixture
            .ide
            .update(cx, |ide, cx| ide.finish_build(built, window, cx));
    });
    cx.run_until_parked();
    assert_eq!(game.margin(cx), "5○");
    f9(&game.fixture, cx, 7);
    assert_eq!(game.margin(cx), "5○ 7○");
    game.press(cx, "shift-f5");
    assert_eq!(game.margin(cx), "5● 7●");
}

#[gpui_kit::test]
fn a_debugger_that_ends_takes_the_program_along(cx: &mut TestAppContext) {
    let game = Game::open(cx);
    game.start(cx);
    game.stop(cx, 4);
    game.debugger().end();
    cx.run_until_parked();
    assert_eq!(
        game.status(cx),
        "The debugger ended unexpectedly, so game.exe was ended"
    );
    assert_eq!(game.margin(cx), "");
    assert_eq!(game.toolbar(cx), "run new open save help");
}

// A stop shows its line.

#[gpui_kit::test]
fn a_stop_opens_the_file_and_marks_the_line(cx: &mut TestAppContext) {
    let game = Game::open(cx);
    game.start(cx);
    game.stop_in_show(cx, 3);
    assert_eq!(game.fixture.files(cx), "game.bas [turn.bm]");
    assert_eq!(game.margin(cx), "3→|");
    assert_eq!(game.fixture.cursor(cx), (3, 1));
    assert_eq!(game.status(cx), "Stopped at turn.bm, line 3, in show");
    game.stop(cx, 4);
    assert_eq!(game.fixture.files(cx), "[game.bas] turn.bm");
    assert_eq!(game.status(cx), "Stopped at game.bas, line 4, in the main module");
}

/// The box for the program's input has the keys while it runs, and the code while it is stopped.
#[gpui_kit::test]
fn the_keys_go_to_the_code_at_a_stop_and_back(cx: &mut TestAppContext) {
    let game = Game::open(cx);
    game.start_console(cx);
    click_box(&game.fixture, cx);
    game.stop(cx, 4);
    game.fixture.with(cx, |window, cx| window.input("'", cx));
    assert!(game.fixture.code(cx).contains("'x = x + 1"), "the keys are in the code");
    game.press(cx, "f5");
    let code = game.fixture.code(cx);
    game.fixture.with(cx, |window, cx| window.input("5", cx));
    assert_eq!(game.fixture.code(cx), code, "the keys are the program's again");
}

// The program goes on line by line.

#[gpui_kit::test]
fn the_step_keys_go_on_and_f5_continues(cx: &mut TestAppContext) {
    let game = Game::open(cx);
    game.start(cx);
    game.stop(cx, 3);
    let thread = [json!({ "threadId": 7 })];
    game.press(cx, "f10");
    assert_eq!(game.debugger().sent("next"), thread);
    game.stop(cx, 4);
    assert_eq!(game.margin(cx), "4→|");
    game.press(cx, "shift-f11");
    assert!(
        game.debugger().sent("stepOut").is_empty(),
        "the main module has no caller"
    );
    game.press(cx, "f11");
    assert_eq!(game.debugger().sent("stepIn"), thread);
    game.stop_in_show(cx, 3);
    game.press(cx, "shift-f11");
    assert_eq!(game.debugger().sent("stepOut"), thread);
    game.stop(cx, 4);
    game.press(cx, "f5");
    assert_eq!(game.debugger().sent("continue"), thread);
    assert_eq!(game.status(cx), "Running game.exe");
    assert_eq!(game.margin(cx), "");
    assert_eq!(game.debuggers.borrow().len(), 1, "nothing was built");
}

#[gpui_kit::test]
fn quick_steps_leave_the_toolbar_and_a_slow_one_shows_that_it_runs(cx: &mut TestAppContext) {
    let game = Game::open(cx);
    game.start(cx);
    game.stop(cx, 2);
    let stopped = "continue step into out stop save help";
    assert_eq!(game.toolbar(cx), stopped);
    for line in 3..8 {
        game.press(cx, "f10");
        assert_eq!(game.toolbar(cx), stopped);
        assert_eq!(
            game.margin(cx),
            format!("{}→|", line - 1),
            "the stop before is still shown"
        );
        cx.executor().advance_clock(Duration::from_millis(50));
        game.stop(cx, line);
        assert_eq!(game.toolbar(cx), stopped);
    }
    // The timers of those steps change nothing.
    game.wait_a_moment(cx);
    assert_eq!(game.toolbar(cx), stopped);

    game.press(cx, "f10");
    game.wait_a_moment(cx);
    assert_eq!(game.status(cx), "Running game.exe");
    assert_eq!(game.toolbar(cx), "run pause stop new open save help");
    assert_eq!(game.margin(cx), "");
    game.stop(cx, 9);
    assert_eq!(game.toolbar(cx), stopped);
}

#[gpui_kit::test]
fn a_step_that_the_debugger_refuses_leaves_the_stop(cx: &mut TestAppContext) {
    let game = Game::open_with(cx, |debugger| debugger.answer("next", |_| Err("no".into())));
    game.start(cx);
    game.stop(cx, 2);
    game.press(cx, "f10");
    assert_eq!(game.status(cx), "The program did not go on: no");
    game.wait_a_moment(cx);
    assert_eq!(game.margin(cx), "2→|");
    game.press(cx, "f5");
    assert_eq!(game.debugger().sent("continue").len(), 1);
}

#[gpui_kit::test]
fn the_debug_menu_holds_the_commands_with_their_keys(cx: &mut TestAppContext) {
    let game = Game::open(cx);
    game.start(cx);
    game.stop(cx, 2);
    game.fixture.open_menu(cx, "Debug");
    let items = game.fixture.menu_items(cx);
    let painted = game.fixture.painted(cx);
    let ctrl = if cfg!(target_os = "macos") {
        "⌘F10"
    } else {
        "Ctrl+F10"
    };
    let shift = if cfg!(target_os = "macos") {
        "⇧F11"
    } else {
        "Shift+F11"
    };
    for (item, key) in [
        ("Continue", "F5"),
        ("Step Over", "F10"),
        ("Step Into", "F11"),
        ("Step Out", shift),
        ("Run to the Cursor", ctrl),
        ("Breakpoint on This Line", "F9"),
    ] {
        assert!(items.iter().any(|found| found == item), "{item} is not in {items:?}");
        assert!(painted.iter().any(|text| text == key), "{key} is not in {painted:?}");
    }
    game.press(cx, "escape");
    game.fixture.choose(cx, "Debug", "Step Over");
    assert_eq!(game.debugger().sent("next").len(), 1);
}

// Starting stopped, Run to the Cursor and Pause.

/// Lets the build of the echoing compiler end, and the debugger start.
fn wait_for_debugger(game: &Game, cx: &mut TestAppContext) {
    wait(&game.fixture, cx, |_, _| !game.debuggers.borrow().is_empty());
    cx.run_until_parked();
}

#[gpui_kit::test]
fn f10_builds_the_program_and_stops_it_at_its_first_statement(cx: &mut TestAppContext) {
    let game = Game::open(cx);
    echoing_compiler(&game.fixture, cx);
    game.press(cx, "f10");
    wait_for_debugger(&game, cx);
    assert!(output(&game.fixture, cx).contains("got --debug"));
    assert_eq!(game.debugger().sent("launch")[0]["stopOnEntry"], true);
    game.event(cx, "initialized", Value::Null);
    game.stop_for(cx, "entry", &[("Main module", "game.bas", 2)]);
    assert_eq!(game.margin(cx), "2→|");
}

#[gpui_kit::test]
fn run_to_the_cursor_leaves_no_breakpoint(cx: &mut TestAppContext) {
    let game = Game::open(cx);
    f9(&game.fixture, cx, 2);
    game.start(cx);
    game.stop(cx, 2);
    go_to_line(&game.fixture, cx, 9);
    game.press(cx, "ctrl-f10");
    assert_eq!(game.told("game.bas"), [2, 9]);
    assert_eq!(game.debugger().sent("continue").len(), 1);
    assert_eq!(game.margin(cx), "2●");
    // Something else stops it before.
    game.stop(cx, 4);
    assert_eq!(game.told("game.bas"), [2]);
    assert_eq!(game.margin(cx), "2● 4→|");
}

#[gpui_kit::test]
fn run_to_the_cursor_starts_the_program(cx: &mut TestAppContext) {
    let game = Game::open(cx);
    echoing_compiler(&game.fixture, cx);
    go_to_line(&game.fixture, cx, 9);
    game.press(cx, "ctrl-f10");
    wait_for_debugger(&game, cx);
    game.event(cx, "initialized", Value::Null);
    assert_eq!(game.told("game.bas"), [9]);
    assert_eq!(game.debugger().sent("launch")[0]["stopOnEntry"], false);
    game.stop(cx, 9);
    assert_eq!(game.told("game.bas"), Vec::<u64>::new());
}

#[gpui_kit::test]
fn pause_stops_a_running_program(cx: &mut TestAppContext) {
    let game = Game::open(cx);
    game.start(cx);
    game.fixture.with(cx, |window, cx| window.click("pause", cx));
    cx.run_until_parked();
    assert_eq!(game.debugger().sent("pause"), [json!({ "threadId": 7 })]);
    game.stop_for(cx, "pause", &[("Main module", "game.bas", 7)]);
    assert_eq!(game.margin(cx), "7→|");
    assert!(!shown(&game.fixture, cx, "pause"));
}

#[gpui_kit::test]
fn a_pause_with_no_line_says_how_to_stop_at_one(cx: &mut TestAppContext) {
    let game = Game::open(cx);
    game.start(cx);
    game.fixture.with(cx, |window, cx| window.click("pause", cx));
    game.stop_for(cx, "pause", &[]);
    assert_eq!(
        game.status(cx),
        "Stopped outside the program's own lines. Set a breakpoint and continue to stop at a line"
    );
}

// Breakpoints while the program runs.

#[gpui_kit::test]
fn a_breakpoint_set_while_the_program_runs_is_told_at_once(cx: &mut TestAppContext) {
    let game = Game::open(cx);
    f9(&game.fixture, cx, 5);
    game.start(cx);
    assert_eq!(game.told("game.bas"), [5]);
    f9(&game.fixture, cx, 7);
    assert_eq!(game.told("game.bas"), [5, 7]);
    f9(&game.fixture, cx, 5);
    assert_eq!(game.told("game.bas"), [7]);
    // The line is deleted, and its breakpoint with it.
    go_to_line(&game.fixture, cx, 7);
    game.press(cx, "shift-down");
    game.press(cx, "delete");
    assert_eq!(game.told("game.bas"), Vec::<u64>::new());
}

/// Chooses Save As and this name.
fn save_as(game: &Game, cx: &mut TestAppContext, name: &str) {
    game.fixture.dialogs.answer(game.fixture.scratch.0.join(name));
    game.fixture.choose(cx, "File", "Save As…");
}

/// The program that runs is the old file's: it keeps that one's breakpoints, and has none of the new file's.
#[gpui_kit::test]
fn save_as_leaves_the_running_program_the_old_file(cx: &mut TestAppContext) {
    let game = Game::open(cx);
    f9(&game.fixture, cx, 5);
    game.start(cx);
    save_as(&game, cx, "copy.bas");
    assert_eq!(game.fixture.files(cx), "[copy.bas]");
    assert_eq!(game.margin(cx), "5○");
    assert_eq!(game.told("game.bas"), [5]);
    // What the debugger says of the old file's breakpoint does not move the new file's.
    game.event(
        cx,
        "breakpoint",
        json!({ "reason": "changed", "breakpoint": { "id": 5, "verified": true, "line": 7 } }),
    );
    assert_eq!(game.margin(cx), "5○");
    f9(&game.fixture, cx, 5);
    assert_eq!(game.told("game.bas"), [5]);
    f9(&game.fixture, cx, 5);
    game.end(cx, 0);
    assert_eq!(game.margin(cx), "5●");
}

/// The breakpoints of a program never saved go to its new file, so the program that runs has none any more.
#[gpui_kit::test]
fn the_first_save_takes_the_breakpoints_from_the_running_program(cx: &mut TestAppContext) {
    let game = Game::open(cx);
    game.fixture.choose(cx, "File", "New");
    game.fixture.type_first(cx, "x = 1\nx = 2\nx = 3\n");
    f9(&game.fixture, cx, 2);
    // Its file in the temporary folder is the one with the highest number.
    let folder = game.fixture.scratch.0.join("untitled");
    let files = std::fs::read_dir(folder).unwrap().map(|file| file.unwrap().path());
    let path = files.max().unwrap();
    let exe = crate::compiler::executable_for(&path);
    let symbols = json!({ "files": [{ "path": path }] }).to_string();
    std::fs::write(format!("{}.debug.json", exe.display()), symbols).unwrap();
    game.start_exe(cx, exe, First::Breakpoint);
    game.event(cx, "initialized", Value::Null);
    let name = path.file_name().unwrap().to_str().unwrap();
    assert_eq!(game.told(name), [2]);
    save_as(&game, cx, "mine.bas");
    assert_eq!(game.told(name), Vec::<u64>::new());
    assert_eq!(game.margin(cx), "2○");
}

/// Save As over a file of the program: that file has other breakpoints now.
#[gpui_kit::test]
fn save_as_over_a_file_of_the_running_program_tells_its_breakpoints(cx: &mut TestAppContext) {
    let game = Game::open(cx);
    game.fixture.open_file(cx, "other.bm", TURN);
    f9(&game.fixture, cx, 3);
    game.start(cx);
    save_as(&game, cx, "turn.bm");
    assert_eq!(game.told("turn.bm"), [3]);
    assert_eq!(game.margin(cx), "3●");
}

#[gpui_kit::test]
fn a_breakpoint_moves_to_the_line_that_can_stop(cx: &mut TestAppContext) {
    let game = Game::open_with(cx, |debugger| {
        debugger.answer("setBreakpoints", |_| {
            Ok(json!({ "breakpoints": [{ "id": 1, "verified": true, "line": 2 }] }))
        });
    });
    f9(&game.fixture, cx, 1);
    game.start(cx);
    assert_eq!(game.margin(cx), "2●");
    game.event(
        cx,
        "breakpoint",
        json!({ "reason": "changed", "breakpoint": { "id": 1, "verified": true, "line": 4 } }),
    );
    assert_eq!(game.margin(cx), "4●");
}

#[gpui_kit::test]
fn a_breakpoint_that_the_program_does_not_have_is_hollow(cx: &mut TestAppContext) {
    let game = Game::open(cx);
    game.fixture.open_file(cx, "other.bas", "a = 1\nb = 2\n");
    f9(&game.fixture, cx, 2);
    game.press(cx, "ctrl-tab");
    game.start(cx);
    game.press(cx, "ctrl-tab");
    assert_eq!(game.fixture.label(cx, "program-name"), "other.bas");
    assert_eq!(game.margin(cx), "2○");
    f9(&game.fixture, cx, 1);
    assert_eq!(game.margin(cx), "1○ 2○");
    game.end(cx, 0);
    assert_eq!(game.margin(cx), "1● 2●");
}

// Errors.

#[gpui_kit::test]
fn an_error_stops_the_program_and_is_named(cx: &mut TestAppContext) {
    let game = Game::open_with(cx, |debugger| {
        debugger.answer("exceptionInfo", |_| {
            Ok(json!({ "description": "Error 5: Illegal function call" }))
        });
    });
    game.start(cx);
    assert_eq!(
        game.debugger().sent("setExceptionBreakpoints"),
        [json!({ "filters": ["qbError"] })]
    );
    game.stop_for(cx, "exception", &[("Main module", "game.bas", 7)]);
    assert_eq!(game.margin(cx), "7→|");
    assert_eq!(
        game.status(cx),
        "Error 5: Illegal function call. Stopped at game.bas, line 7, in the main module"
    );
}

#[gpui_kit::test]
fn the_choice_for_errors_is_kept_for_the_program(cx: &mut TestAppContext) {
    let mut game = Game::open(cx);
    game.start(cx);
    game.fixture.choose(cx, "Debug", "Stop Where an Error Happens");
    assert_eq!(
        game.debugger().sent("setExceptionBreakpoints")[1],
        json!({ "filters": [] }),
        "at once"
    );
    game.press(cx, "shift-f5");
    let debuggers = game.debuggers.clone();
    game.fixture = game.fixture.restart_debugging(
        cx,
        Rc::new(move || {
            let (client, stand_in) = StandIn::client();
            debuggers.borrow_mut().push(stand_in);
            client
        }),
    );
    game.start(cx);
    assert_eq!(
        game.debugger().sent("setExceptionBreakpoints"),
        [json!({ "filters": [] })]
    );
}

// The code can be edited while the program runs.

#[gpui_kit::test]
fn the_lines_are_those_of_the_text_that_was_built(cx: &mut TestAppContext) {
    let game = Game::open(cx);
    f9(&game.fixture, cx, 7);
    game.start(cx);
    game.stop(cx, 4);
    game.fixture.type_first(cx, "REM new\n");
    assert_eq!(game.margin(cx), "8● 5→|");
    game.press(cx, "f10");
    game.stop(cx, 5);
    assert_eq!(game.margin(cx), "8● 6→|");
    assert_eq!(
        game.status(cx),
        "Stopped at game.bas, line 6, in the main module. game.bas was changed since the build"
    );
    // The debugger is told the lines it knows, and a line that is new cannot stop the program.
    f9(&game.fixture, cx, 10);
    assert_eq!(game.told("game.bas"), [7, 9]);
    f9(&game.fixture, cx, 1);
    assert_eq!(game.told("game.bas"), [7, 9]);
    assert_eq!(game.margin(cx), "1○ 8● 10● 6→|");
    // The next line is deleted: the nearest above it is shown.
    go_to_line(&game.fixture, cx, 6);
    game.press(cx, "shift-down");
    game.press(cx, "delete");
    assert_eq!(game.margin(cx), "1○ 7● 9● 5→|");
}

// The call stack and the values.

/// Lets the debugger answer about the variables: `total` with a number, `A` with three elements, and the SUB's `n`. The
/// answer is where the number is.
pub fn with_values(debugger: &StandIn, total: i64) -> Arc<Mutex<i64>> {
    let total = Arc::new(Mutex::new(total));
    let item = |name: &str, value: String, kind: &str, reference: i64| json!({ "name": name, "value": value, "type": kind, "variablesReference": reference });
    debugger.answer("scopes", |asked| {
        let in_show = asked["frameId"] == 100;
        Ok(json!({ "scopes": [
            { "name": "Locals", "variablesReference": i64::from(in_show) },
            { "name": "Main module", "variablesReference": 2 },
        ] }))
    });
    let now = total.clone();
    debugger.answer("variables", move |asked| {
        let now = now.lock().unwrap().to_string();
        Ok(json!({ "variables": match asked["variablesReference"].as_i64() {
            Some(1) => vec![item("N", "21".into(), "SINGLE", 0)],
            Some(2) => vec![item("TOTAL", now, "INTEGER", 0), item("A", "(1 TO 3)".into(), "SINGLE", 3)],
            _ => (1..4).map(|ix| item(&format!("A({ix})"), ix.to_string(), "SINGLE", 0)).collect(),
        } }))
    });
    let now = total.clone();
    debugger.answer("evaluate", move |asked| {
        let now = now.lock().unwrap().to_string();
        match asked["expression"].as_str() {
            Some("total") => Ok(json!({ "result": now, "type": "INTEGER", "variablesReference": 0 })),
            Some("a(2)") => Ok(json!({ "result": "\"two\"", "type": "STRING", "variablesReference": 0 })),
            _ => Err("not a variable here".into()),
        }
    });
    for command in ["setVariable", "setExpression"] {
        let now = total.clone();
        debugger.answer(command, move |asked| {
            let typed = asked["value"].as_str().unwrap();
            match typed.parse::<i16>() {
                Ok(value) => {
                    *now.lock().unwrap() = value.into();
                    Ok(json!({ "value": typed }))
                }
                Err(_) => Err(format!("{typed} is out of the range of INTEGER")),
            }
        });
    }
    total
}

impl Game {
    /// Starts the program, whose variables the debugger knows. The answer is where `total` is.
    fn start_with_values(&self, cx: &mut TestAppContext, total: i64) -> Arc<Mutex<i64>> {
        self.start(cx);
        with_values(&self.debugger(), total)
    }

    /// The rows of the tab Variables or Watch, as a screen reader says them.
    fn values(&self, cx: &mut TestAppContext) -> Vec<String> {
        self.fixture.with(cx, |window, _| {
            let rows = (0usize..).map_while(|ix| window.try_find(("value", ix)));
            rows.map(|row| row.label().unwrap_or_default().to_string()).collect()
        })
    }

    /// The rows of the Call Stack tab.
    fn calls(&self, cx: &mut TestAppContext) -> Vec<String> {
        self.fixture.with(cx, |window, _| {
            let rows = (0usize..).map_while(|ix| window.try_find(("frame", ix)));
            rows.map(|row| row.label().unwrap_or_default().to_string()).collect()
        })
    }

    /// Clicks on what has this name and number.
    fn click(&self, cx: &mut TestAppContext, id: &'static str, ix: usize) {
        self.fixture.with(cx, |window, cx| window.click((id, ix), cx));
        cx.run_until_parked();
    }

    /// Double-clicks on a row of Variables or Watch.
    fn double_click(&self, cx: &mut TestAppContext, ix: usize) {
        self.fixture
            .with(cx, |window, cx| window.double_click(("value", ix), cx));
        cx.run_until_parked();
    }

    /// Types over what is selected, then presses Enter.
    fn type_value(&self, cx: &mut TestAppContext, value: &str) {
        type_line(&self.fixture, cx, value);
        cx.run_until_parked();
    }

    /// Which side panels are open, with their tabs in front.
    fn panels(&self, cx: &mut TestAppContext) -> String {
        let label = |cx: &mut TestAppContext, id| {
            if shown(&self.fixture, cx, id) {
                self.fixture.label(cx, id)
            } else {
                "closed".into()
            }
        };
        format!("{}, {}", label(cx, "left-panel"), label(cx, "help-panel"))
    }

    /// The tabs of a side panel.
    fn tabs(&self, cx: &mut TestAppContext, bar: &'static str) -> String {
        self.fixture.with(cx, |window, _| {
            let mut bar = window.within(bar);
            let inner = bar.within("tabs-inner");
            let tabs = (0usize..).map_while(|ix| inner.try_find(ix));
            let names = tabs.map(|tab| tab.label().unwrap_or_default().to_string());
            names.collect::<Vec<_>>().join(", ")
        })
    }
}

#[gpui_kit::test]
fn the_caller_shows_its_line_and_its_variables(cx: &mut TestAppContext) {
    let game = Game::open(cx);
    game.start_with_values(cx, 42);
    game.stop_in_show(cx, 3);
    assert_eq!(game.panels(cx), "Run and Debug, Variables");
    assert_eq!(
        game.calls(cx),
        ["SUB show, turn.bm line 3", "Main module, game.bas line 3"]
    );
    let in_main = ["Main module", "TOTAL = 42, INTEGER", "A = (1 TO 3), SINGLE"];
    assert_eq!(game.values(cx)[..2], ["SUB show", "N = 21, SINGLE"]);
    assert_eq!(game.values(cx)[2..], in_main);
    game.click(cx, "frame", 1);
    assert_eq!(game.fixture.files(cx), "[game.bas] turn.bm");
    assert_eq!(game.margin(cx), "3↵|");
    assert_eq!(game.values(cx), in_main);
    game.click(cx, "frame", 0);
    assert_eq!(game.margin(cx), "3→|");
    assert_eq!(game.values(cx).len(), 5);
}

#[gpui_kit::test]
fn an_array_stays_open_and_a_changed_value_stands_out(cx: &mut TestAppContext) {
    let game = Game::open(cx);
    let total = game.start_with_values(cx, 1);
    game.stop(cx, 4);
    assert_eq!(
        game.values(cx),
        ["Main module", "TOTAL = 1, INTEGER", "A = (1 TO 3), SINGLE"]
    );
    game.click(cx, "open-value", 2);
    let elements = ["A(1) = 1, SINGLE", "A(2) = 2, SINGLE", "A(3) = 3, SINGLE"];
    assert_eq!(game.values(cx)[3..], elements);
    game.press(cx, "f10");
    *total.lock().unwrap() = 2;
    game.stop(cx, 5);
    assert_eq!(game.values(cx)[1], "TOTAL = 2, INTEGER, changed");
    assert_eq!(game.values(cx)[3..], elements);
    game.press(cx, "f10");
    game.stop(cx, 6);
    assert_eq!(game.values(cx)[1], "TOTAL = 2, INTEGER");
    game.click(cx, "open-value", 2);
    assert_eq!(game.values(cx).len(), 3);
}

#[gpui_kit::test]
fn values_are_shown_only_while_the_program_is_stopped(cx: &mut TestAppContext) {
    let game = Game::open(cx);
    game.start_with_values(cx, 1);
    game.stop(cx, 4);
    let rows = game.values(cx);
    // During a quick step they stay, so that nothing flickers.
    game.press(cx, "f10");
    assert_eq!(game.values(cx), rows);
    game.wait_a_moment(cx);
    assert!(game.values(cx).is_empty());
    assert!(game.calls(cx).is_empty());
    assert_eq!(game.fixture.label(cx, "values-note"), "The program runs.");
    game.stop(cx, 5);
    assert_eq!(game.values(cx), rows);
    game.press(cx, "f5");
    assert!(game.values(cx).is_empty());
}

#[gpui_kit::test]
fn values_of_an_earlier_stop_are_dropped(cx: &mut TestAppContext) {
    let game = Game::open(cx);
    game.start_with_values(cx, 1);
    game.debugger().silence("scopes");
    game.stop(cx, 4);
    assert!(game.values(cx).is_empty());
    game.press(cx, "f5");
    // The answer comes when the debugger ends; by then nobody waits for it.
    game.debugger().end();
    cx.run_until_parked();
    assert!(game.values(cx).is_empty());
}

#[gpui_kit::test]
fn watched_names_are_kept_with_the_program(cx: &mut TestAppContext) {
    let mut game = Game::open(cx);
    // Before the program runs, from the code.
    go_to_line(&game.fixture, cx, 7);
    game.press(cx, "right");
    game.press(cx, "right");
    game.fixture.choose(cx, "Debug", "Watch This Name");
    assert_eq!(
        game.status(cx),
        "y is watched: its value is shown when the program stops"
    );
    // In the remark, and on a number.
    for (line, right) in [(1, 6), (2, 5)] {
        go_to_line(&game.fixture, cx, line);
        for _ in 0..right {
            game.press(cx, "right");
        }
        game.fixture.choose(cx, "Debug", "Watch This Name");
        assert_eq!(game.status(cx), "There is no variable here to watch", "line {line}");
    }

    game.start_with_values(cx, 7);
    game.stop(cx, 4);
    game.fixture.choose(cx, "View", "Watch");
    for name in ["total", "a(2)", "x + 1", "TOTAL"] {
        type_line(&game.fixture, cx, name);
        cx.run_until_parked();
    }
    let rows = [
        "y: not a variable here",
        "total = 7, INTEGER",
        "a(2) = \"two\", STRING",
        "x + 1: Watch takes a variable, an element or a member, and not an expression yet",
    ];
    assert_eq!(game.values(cx), rows);
    game.press(cx, "shift-f5");

    game.fixture = game.fixture.restart_debugging(cx, {
        let debuggers = game.debuggers.clone();
        Rc::new(move || {
            let (client, stand_in) = StandIn::client();
            debuggers.borrow_mut().push(stand_in);
            client
        })
    });
    game.start_with_values(cx, 7);
    game.stop(cx, 4);
    game.fixture.choose(cx, "View", "Watch");
    assert_eq!(game.values(cx), rows);
    // While the program runs, the names are there without a value.
    game.press(cx, "f5");
    assert_eq!(game.values(cx), ["y", "total", "a(2)", "x + 1"]);
    game.stop(cx, 5);
    game.click(cx, "unwatch", 0);
    game.click(cx, "value", 1);
    game.press(cx, "delete");
    assert_eq!(game.values(cx).len(), 2);
    assert!(game.values(cx)[0].starts_with("total"));
}

/// Rests the mouse on a line of the file in front, from 1, at the byte `column`. The answer is every text on the screen.
fn hover(game: &Game, cx: &mut TestAppContext, line: usize, column: usize) -> Vec<String> {
    game.fixture.with(cx, |window, cx| {
        let editor = game.fixture.ide.read(cx).editor().clone();
        let state = editor.read(cx);
        let offset = state.text().line_start_offset(line - 1) + column;
        let bounds = state.range_to_bounds(&(offset..offset + 1)).expect("in view");
        let at = bounds.origin + point(px(2.), px(4.));
        window.dispatch_event(
            gpui_kit::PlatformInput::MouseMove(gpui_kit::MouseMoveEvent {
                position: at,
                ..Default::default()
            }),
            cx,
        );
    });
    game.wait_a_moment(cx);
    game.fixture.painted(cx)
}

#[gpui_kit::test]
fn the_mouse_shows_a_value_while_the_program_is_stopped(cx: &mut TestAppContext) {
    let game = Game::open(cx);
    game.fixture.write("turn.bm", TURN);
    game.start_with_values(cx, 42);
    game.fixture.open_file(cx, "turn.bm", TURN);
    let asked = |game: &Game| {
        let sent = game.debugger().sent("evaluate");
        sent.iter().filter(|asked| asked["context"] == "hover").count()
    };
    hover(&game, cx, 3, 3);
    assert_eq!(asked(&game), 0, "it runs");
    game.stop_in_show(cx, 3);
    let painted = hover(&game, cx, 4, 9);
    assert_eq!(game.debugger().sent("evaluate").last().unwrap()["expression"], "total");
    assert!(painted.iter().any(|text| text.contains("42")), "{painted:?}");
    assert_eq!(asked(&game), 1);
    // A word in a remark is no variable.
    hover(&game, cx, 1, 5);
    assert_eq!(asked(&game), 1);
}

#[gpui_kit::test]
fn a_value_is_changed_by_typing_another(cx: &mut TestAppContext) {
    let game = Game::open(cx);
    let total = game.start_with_values(cx, 1);
    game.stop_in_show(cx, 3);
    game.double_click(cx, 3);
    game.type_value(cx, "42");
    let written = game.debugger().sent("setVariable");
    assert_eq!(
        written,
        [json!({ "variablesReference": 2, "name": "TOTAL", "value": "42" })]
    );
    assert_eq!(*total.lock().unwrap(), 42);
    assert_eq!(game.values(cx)[3], "TOTAL = 42, INTEGER");

    // One that it cannot hold stays in the box, with the reason. Enter opens the box too.
    game.press(cx, "enter");
    game.type_value(cx, "40000");
    assert_eq!(
        game.fixture.label(cx, "value-refused"),
        "40000 is out of the range of INTEGER"
    );
    assert_eq!(*total.lock().unwrap(), 42);
    // What was typed is there still.
    game.press(cx, "backspace");
    assert!(!shown(&game.fixture, cx, "value-refused"));
    game.press(cx, "enter");
    assert_eq!(*total.lock().unwrap(), 4000);

    // Esc changes nothing, and the panel stays open.
    game.press(cx, "enter");
    game.fixture.with(cx, |window, cx| window.input("7", cx));
    game.press(cx, "escape");
    assert_eq!(*total.lock().unwrap(), 4000);
    assert_eq!(game.panels(cx), "Run and Debug, Variables");

    // The arrows go to the next row, which has parts and opens.
    game.press(cx, "down");
    game.press(cx, "right");
    assert_eq!(game.values(cx).len(), 8);
    game.press(cx, "left");
    assert_eq!(game.values(cx).len(), 5);

    // A step with a box open closes it, and the keys go on working.
    game.press(cx, "up");
    game.press(cx, "enter");
    game.press(cx, "f10");
    game.stop_in_show(cx, 4);
    game.press(cx, "f10");
    assert_eq!(game.debugger().sent("next").len(), 2);
}

#[gpui_kit::test]
fn a_watched_string_is_changed_by_its_name(cx: &mut TestAppContext) {
    let game = Game::open(cx);
    game.start_with_values(cx, 1);
    game.stop(cx, 4);
    game.fixture.choose(cx, "View", "Watch");
    type_line(&game.fixture, cx, "a(2)");
    cx.run_until_parked();
    game.debugger().answer("setExpression", |_| Ok(json!({})));
    game.double_click(cx, 0);
    game.type_value(cx, "\"three\"");
    assert_eq!(
        game.debugger().sent("setExpression"),
        [json!({ "expression": "a(2)", "frameId": 200, "value": "\"three\"" })]
    );
}

// The debugger's panels come and go with the stop.

#[gpui_kit::test]
fn the_panels_are_as_before_once_the_program_ended(cx: &mut TestAppContext) {
    let game = Game::open(cx);
    game.fixture.choose(cx, "Help", "About");
    let before = game.panels(cx);
    assert!(before.starts_with("Files, "), "{before}");
    game.start(cx);
    assert_eq!(game.panels(cx), before);
    game.stop(cx, 4);
    assert_eq!(game.panels(cx), "Run and Debug, Variables");
    game.end(cx, 0);
    assert_eq!(game.panels(cx), before);
}

#[gpui_kit::test]
fn a_tab_chosen_at_a_stop_stays(cx: &mut TestAppContext) {
    let game = Game::open(cx);
    game.fixture.choose(cx, "Help", "About");
    game.start(cx);
    game.stop(cx, 4);
    game.fixture.choose(cx, "File", "History of This File");
    assert_eq!(game.tabs(cx, "right-tabs"), "Help, History, Variables, Watch");
    game.end(cx, 0);
    assert_eq!(game.panels(cx), "Files, History");
    assert_eq!(game.tabs(cx, "right-tabs"), "Help, History");
    // The view is there without a program too, and then stays.
    game.fixture.choose(cx, "View", "Run and Debug");
    let says = game.fixture.text_in(cx, "left-panel");
    assert!(
        says.contains("No program runs") && says.contains("No breakpoint"),
        "{says}"
    );
    game.start(cx);
    game.stop(cx, 4);
    game.end(cx, 0);
    assert_eq!(game.panels(cx), "Run and Debug, History");
}

#[gpui_kit::test]
fn a_panel_that_the_user_closed_stays_closed(cx: &mut TestAppContext) {
    let game = Game::open(cx);
    game.start(cx);
    game.stop(cx, 4);
    game.fixture.with(cx, |window, cx| window.click("icon-debug", cx));
    game.press(cx, "f10");
    game.stop(cx, 5);
    assert_eq!(game.panels(cx), "closed, Variables");
    // At the next run they open again.
    game.press(cx, "shift-f5");
    assert_eq!(game.panels(cx), "closed, closed");
    game.start(cx);
    game.stop(cx, 4);
    assert_eq!(game.panels(cx), "Run and Debug, Variables");
}

/// The call stack that a stop opened does not open the left panel at the next start.
#[gpui_kit::test]
fn a_panel_closed_before_the_stop_is_closed_at_the_next_start(cx: &mut TestAppContext) {
    let game = Game::open(cx);
    game.fixture.with(cx, |window, cx| window.click("icon-files", cx));
    game.start(cx);
    game.stop(cx, 4);
    assert_eq!(game.panels(cx), "Run and Debug, Variables");
    let fixture = game.fixture.restart(cx);
    assert!(!shown(&fixture, cx, "left-panel"));
}

/// A tab that the user chose at a stop does.
#[gpui_kit::test]
fn a_panel_opened_at_a_stop_is_open_at_the_next_start(cx: &mut TestAppContext) {
    let game = Game::open(cx);
    game.fixture.with(cx, |window, cx| window.click("icon-files", cx));
    game.start(cx);
    game.stop(cx, 4);
    game.fixture.choose(cx, "View", "Files");
    assert_eq!(game.panels(cx), "Files, Variables");
    let fixture = game.fixture.restart(cx);
    assert_eq!(fixture.label(cx, "left-panel"), "Files");
}

#[gpui_kit::test]
fn help_at_a_stop_leaves_the_tabs_of_the_values(cx: &mut TestAppContext) {
    let game = Game::open(cx);
    game.start(cx);
    game.stop(cx, 5);
    game.press(cx, "f1");
    assert_ne!(game.panels(cx), "Run and Debug, Variables");
    assert_eq!(game.tabs(cx, "right-tabs"), "Help, History, Variables, Watch");
}

// The keys.

#[gpui_kit::test]
fn f5_runs_with_the_debugger_and_ctrl_f5_without(cx: &mut TestAppContext) {
    let game = Game::open(cx);
    echoing_compiler(&game.fixture, cx);
    game.press(cx, "ctrl-f5");
    wait(&game.fixture, cx, |fixture, cx| output(fixture, cx).contains("got"));
    assert!(!output(&game.fixture, cx).contains("--debug"));
    assert!(game.debuggers.borrow().is_empty());
    game.press(cx, "f5");
    wait_for_debugger(&game, cx);
    assert!(output(&game.fixture, cx).contains("got --debug"));
    game.event(cx, "initialized", Value::Null);
    game.stop(cx, 4);

    // Ctrl+F5 at a stop ends the program and builds it anew.
    game.press(cx, "ctrl-f5");
    assert_eq!(game.debugger().sent("disconnect").len(), 1);
    wait(&game.fixture, cx, |fixture, cx| {
        let text = output(fixture, cx);
        text.contains("got") && !text.contains("--debug")
    });
    assert_eq!(game.debuggers.borrow().len(), 1);
}
