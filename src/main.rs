//! An IDE for QB64Rust: one window with an editor, Run, help and the errors, on gpui.
//!
//! The language server and the compiler are QB64Rust's own `qb64rust lsp` and `qb64rust`; this program only draws
//! the window and talks to them.

// A Windows program with a window of its own, so no console opens beside it.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod assets;
mod book;
mod breakpoints;
#[cfg(test)]
mod breakpoints_tests;
mod comment;
mod compiler;
mod dap_client;
#[cfg(test)]
mod debugging_tests;
mod edits;
mod file_changes;
mod files;
#[cfg(test)]
mod files_changing_tests;
#[cfg(test)]
mod files_marks_tests;
#[cfg(test)]
mod files_panel_tests;
#[cfg(test)]
mod files_tests;
#[cfg(test)]
mod find_files_tests;
mod folder;
mod folding;
mod git_state;
mod health;
#[cfg(test)]
mod help_tests;
mod highlight;
mod history;
#[cfg(test)]
mod installation_tests;
#[cfg(test)]
mod library_tests;
mod look;
mod lsp_client;
mod menus;
mod new_version;
mod opening;
#[cfg(test)]
mod opening_tests;
mod place;
mod places;
#[cfg(test)]
mod plain_text_tests;
mod problems;
mod program;
mod providers;
mod run_options;
#[cfg(test)]
mod running_tests;
#[cfg(all(test, windows))]
mod screenshot_tests;
mod search;
mod session;
mod settings;
#[cfg(test)]
mod settings_tests;
mod setup;
mod snippets;
#[cfg(test)]
mod tools_tests;
#[cfg(test)]
mod typing_tests;
mod values;
#[cfg(test)]
mod window_layout_tests;
#[cfg(test)]
mod window_tests;

use gpui_kit::*;

/// Where the window opens: where it was, when that screen is there, else at its first place on the main screen.
fn window_bounds(earlier: Option<session::WindowPlace>, cx: &App) -> WindowBounds {
    let again = earlier.and_then(|earlier| {
        let screens: Vec<_> = cx.displays().iter().map(|display| display.visible_bounds()).collect();
        let was = Bounds {
            origin: point(px(earlier.x), px(earlier.y)),
            size: size(px(earlier.width), px(earlier.height)),
        };
        Some((place::again(was, &screens)?, earlier.maximized))
    });
    match again {
        Some((bounds, true)) => WindowBounds::Maximized(bounds),
        Some((bounds, false)) => WindowBounds::Windowed(bounds),
        None => match cx.primary_display() {
            Some(display) => WindowBounds::Windowed(place::first(display.visible_bounds())),
            None => WindowBounds::centered(None, size(px(1100.), px(720.)), cx),
        },
    }
}

fn main() {
    let files = match opening::read_arguments(std::env::args_os().skip(1)) {
        Ok(opening::Asked::Window(files)) => files,
        Ok(opening::Asked::Check(report)) => {
            let setup = setup::Setup::from_system();
            let installation = health::Installation::of(&setup);
            std::process::exit(health::check_to_file(&installation, &*setup.probes, &report));
        }
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(2);
        }
    };
    open_window(files);
}

/// Opens the window with `files`, or gives them to an IDE that runs.
fn open_window(files: Vec<std::path::PathBuf>) {
    let mut setup = setup::Setup::from_system();
    let mut starting = opening::starting(&setup.data);
    if !files.is_empty() && session::one_runs(&setup.data) {
        // The wait is long, and another start need not wait for it.
        drop(starting);
        if opening::hand_over(&setup.data, &files, opening::PATIENCE) {
            return;
        }
        starting = opening::starting(&setup.data);
    }
    let (session, restored) = session::Session::open(&setup.data);
    // The requests are claimed from now on, though the window comes later: a file opened meanwhile waits for it.
    setup.requests = Some(opening::watch(&setup.data));
    setup.files = files;
    drop(starting);
    gpui_kit::application().with_assets(assets::Assets).run(move |cx| {
        gpui_kit::init(cx);
        highlight::register(cx);
        menus::init(cx);
        let options = WindowOptions {
            window_bounds: Some(window_bounds(restored.window, cx)),
            titlebar: Some(TitlebarOptions {
                title: Some("QB64Rust IDE".into()),
                ..Default::default()
            }),
            ..Default::default()
        };
        gpui_kit::open_window(options, cx, |window, cx| {
            cx.new(|cx| app::Ide::new(setup, session, restored, window, cx))
        })
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}
