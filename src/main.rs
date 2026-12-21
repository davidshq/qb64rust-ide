//! A prototype of a beginner's IDE for QB64Rust: one window with an editor, Run, help and the errors, on gpui.
//!
//! The language server and the compiler are QB64Rust's own `qb64rust lsp` and `qb64rust`; this program only draws
//! the window and talks to them.

// A Windows program with a window of its own, so no console opens beside it.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod compiler;
mod highlight;
mod lsp_client;
mod providers;

use gpui_kit::*;

fn main() {
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(move |cx| {
            gpui_kit::init(cx);
            highlight::register(cx);
            app::bind_keys(cx);
            let bounds = Bounds::centered(None, size(px(1100.), px(720.)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some("QB64Rust".into()),
                    ..Default::default()
                }),
                ..Default::default()
            };
            gpui_kit::open_window(options, cx, |window, cx| cx.new(|cx| app::Ide::new(window, cx)))
                .detach_and_log_err(cx);
            cx.activate(true);
        });
}
