//! A prototype of a beginner's IDE for QB64Rust: one window with an editor, Run, help and the errors, on gpui.
//!
//! The language server and the compiler are QB64Rust's own `qb64rust lsp` and `qb64rust`; this program only draws
//! the window and talks to them.

// A Windows program with a window of its own, so no console opens beside it.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod book;
mod comment;
mod compiler;
mod edits;
mod files;
#[cfg(test)]
mod files_tests;
#[cfg(test)]
mod help_tests;
mod highlight;
mod history;
#[cfg(test)]
mod library_tests;
mod look;
mod lsp_client;
mod menus;
mod place;
mod places;
mod program;
mod providers;
mod run_options;
#[cfg(test)]
mod running_tests;
#[cfg(all(test, windows))]
mod screenshot_tests;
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
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(move |cx| {
            gpui_kit::init(cx);
            highlight::register(cx);
            menus::init(cx);
            let setup = setup::Setup::from_system();
            let (session, restored) = session::Session::open(&setup.data);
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
