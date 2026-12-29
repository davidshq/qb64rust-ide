//! Pictures of the real window, drawn without a screen, for what the window tests cannot see: where things are
//! drawn, and that text is drawn at all. Each test also saves its picture in `target/screenshots/` to look at.
//!
//! gpui draws a window to an image without a screen only on macOS and Linux. On Windows these tests hand it wgpu's
//! renderer and text system, as gpui's Linux build uses; the IDE itself draws with Direct3D 11 and DirectWrite. So a
//! picture here shows the IDE's layout with text measured by another text system: what is sized by its text, such
//! as a button or a tab, can be a few pixels off from the real window.

use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::component::Theme;
use gpui_kit::component::input::RopeExt as _;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AnyWindowHandle, AppContext, Bounds, Entity, HeadlessAppContext, Pixels, PlatformHeadlessRenderer, WindowBounds,
    WindowOptions, px, size,
};
use image::RgbaImage;

use serde_json::json;

use crate::app::{First, Ide};
use crate::assets::Assets;
use crate::compiler::{Built, Message, Severity};
use crate::dap_client::StandIn;
use crate::debugging_tests::with_values;
use crate::menus::{FindInFiles, ShowBreakpoints, ShowFiles, ToggleBreakpoint};
use crate::session::Session;
use crate::settings::{Colors, Settings};
use crate::setup::Setup;
use crate::window_tests::{QueuedDialogs, Scratch};

/// The window's size in the pictures.
const WIDTH: f32 = 1100.;
const HEIGHT: f32 = 720.;

/// The fonts the pictures use, from Windows' own folder: the interface font, its heavier weights, the code font,
/// and Segoe UI Symbol for the panels' ✕.
const FONTS: [&str; 5] = [
    "segoeui.ttf",
    "seguisb.ttf",
    "segoeuib.ttf",
    "consola.ttf",
    "seguisym.ttf",
];

/// The code font, set by name: the theme otherwise picks one once per process, from whichever text system asks
/// first, and the window tests' stub text system may ask before this one.
const CODE_FONT: &str = "Consolas";

/// An app that draws with wgpu's renderer and lays text out with wgpu's text system.
///
/// The text system holds only `FONTS`, not the system's fonts: given Segoe UI Emoji, it takes ✕ as an emoji, draws it
/// as a one-byte mask and hands that to a four-byte color texture, which wgpu rejects (a fault of
/// `gpui_renderer_wgpu` 0.3.0, found 2026-12-21).
fn context() -> HeadlessAppContext {
    let text = gpui_renderer_wgpu::CosmicTextSystem::new_without_system_fonts("Segoe UI");
    let folder = PathBuf::from(std::env::var_os("WINDIR").expect("WINDIR is set")).join("Fonts");
    let fonts = FONTS
        .iter()
        .map(|name| {
            std::fs::read(folder.join(name))
                .unwrap_or_else(|error| panic!("{name}: {error}"))
                .into()
        })
        .collect();
    gpui_kit::PlatformTextSystem::add_fonts(&text, fonts).expect("the fonts load");
    let mut cx = HeadlessAppContext::with_platform(Arc::new(text), Arc::new(Assets), || {
        let renderer = gpui_renderer_wgpu::WgpuHeadlessRenderer::new()?;
        Ok(Some(Box::new(renderer) as Box<dyn PlatformHeadlessRenderer>))
    });
    cx.update(|cx| {
        gpui_kit::init(cx);
        Theme::global_mut(cx).mono_font_family = CODE_FONT.into();
        crate::highlight::register(cx);
        crate::menus::init(cx);
    });
    cx
}

/// The value of a task that has already finished, such as opening a window after `run_until_parked`.
fn ready<T: 'static>(task: gpui_kit::Task<T>) -> T {
    use std::future::Future as _;
    let mut task = std::pin::pin!(task);
    match task
        .as_mut()
        .poll(&mut std::task::Context::from_waker(std::task::Waker::noop()))
    {
        std::task::Poll::Ready(value) => value,
        std::task::Poll::Pending => panic!("the task has not finished"),
    }
}

/// Opens the IDE's window, unseen, with no compiler and a scratch folder, as the window tests do.
fn open(cx: &mut HeadlessAppContext, scratch: &Scratch) -> (AnyWindowHandle, Entity<Ide>) {
    open_with(cx, scratch, |_| {})
}

/// [`open`] with another setup.
fn open_with(
    cx: &mut HeadlessAppContext,
    scratch: &Scratch,
    change: impl FnOnce(&mut Setup),
) -> (AnyWindowHandle, Entity<Ide>) {
    let mut setup = Setup {
        compiler: None,
        toolchain: None,
        reference: None,
        untitled_folder: scratch.0.join("untitled"),
        documents: scratch.0.clone(),
        data: scratch.0.join("data"),
        files: Vec::new(),
        requests: None,
        dialogs: Rc::new(QueuedDialogs::default()),
        probes: crate::health::tests::no_probes(),
        latest: std::sync::Arc::new(|| Ok(None)),
        server: None,
        debugger: None,
    };
    change(&mut setup);
    let (session, restored) = Session::open(&setup.data);
    let opening = cx.update(|cx| {
        gpui_kit::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds {
                    origin: Default::default(),
                    size: size(px(WIDTH), px(HEIGHT)),
                })),
                focus: false,
                show: false,
                ..Default::default()
            },
            cx,
            move |window, cx| cx.new(|cx| Ide::new(setup, session, restored, window, cx)),
        )
    });
    cx.run_until_parked();
    ready(opening).expect("the window opened")
}

/// The bounds of the element with this id, after drawing a frame.
fn bounds(cx: &mut HeadlessAppContext, window: AnyWindowHandle, id: impl Into<gpui_kit::ElementId>) -> Bounds<Pixels> {
    let id = id.into();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.find(id).bounds()
    })
    .unwrap()
}

/// Draws the window and saves the picture as `target/screenshots/<name>.png`.
fn picture(cx: &mut HeadlessAppContext, window: AnyWindowHandle, name: &str) -> RgbaImage {
    let image = cx.capture_screenshot(window).expect("wgpu draws the window");
    let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join("screenshots");
    std::fs::create_dir_all(&folder).unwrap();
    image.save(folder.join(format!("{name}.png"))).unwrap();
    image
}

/// How many pixels inside `area` (in window pixels) differ clearly from `background`.
fn ink(image: &RgbaImage, area: Bounds<Pixels>, background: [u8; 3]) -> usize {
    let scale = image.width() as f32 / WIDTH;
    let to_device = |value: Pixels| (f32::from(value) * scale) as u32;
    let (left, top) = (to_device(area.left()), to_device(area.top()));
    let (right, bottom) = (
        to_device(area.right()).min(image.width()),
        to_device(area.bottom()).min(image.height()),
    );
    let mut count = 0;
    for y in top..bottom {
        for x in left..right {
            let [r, g, b, _] = image.get_pixel(x, y).0;
            let distance = [r, g, b]
                .iter()
                .zip(background)
                .map(|(a, b)| a.abs_diff(b) as u32)
                .sum::<u32>();
            if distance > 96 {
                count += 1;
            }
        }
    }
    count
}

/// The color at a point of the window, in window pixels.
fn color_at(image: &RgbaImage, x: Pixels, y: Pixels) -> [u8; 3] {
    let scale = image.width() as f32 / WIDTH;
    let [r, g, b, _] = image
        .get_pixel((f32::from(x) * scale) as u32, (f32::from(y) * scale) as u32)
        .0;
    [r, g, b]
}

/// The marks beside the code are drawn, in the colors of every theme.
#[test]
fn a_breakpoint_is_drawn_beside_its_line_in_every_theme() {
    let mut cx = context();
    let scratch = Scratch::new();
    let (window, ide) = open(&mut cx, &scratch);
    cx.update_window(window, |_, window, cx| {
        window.dispatch_action(Box::new(ToggleBreakpoint), cx);
        window.dispatch_action(Box::new(ShowBreakpoints), cx);
    })
    .unwrap();
    cx.run_until_parked();
    for (colors, name) in THEMES {
        set_colors(&mut cx, window, colors);
        let image = picture(&mut cx, window, &format!("breakpoint-{name}"));
        let (first, second) = (mark(&mut cx, &ide, 0), mark(&mut cx, &ide, 1));
        let background = color_at(&image, first.right() + px(400.), first.bottom() + px(100.));
        let drawn = [ink(&image, first, background), ink(&image, second, background)];
        assert!(drawn[0] > 60 && drawn[1] == 0, "{name}: {drawn:?} pixels of ink");
    }
}

/// The tree of files is drawn, with the file in front marked, in the colors of every theme.
#[test]
fn the_files_are_drawn_in_every_theme() {
    let mut cx = context();
    let scratch = Scratch::new();
    for (name, text) in [
        ("cws/cws.bas", "PRINT 1\n"),
        ("cws/qb64rust.toml", ""),
        ("cws/commands/army.bm", "SUB army\nEND SUB\n"),
        ("cws/commands/navy.bm", ""),
        ("cws/draw/map.bm", ""),
    ] {
        let path = scratch.0.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    let files = ["cws/cws.bas", "cws/commands/army.bm"].map(|name| scratch.0.join(name));
    let (window, _ide) = open_with(&mut cx, &scratch, |setup| setup.files.extend(files));
    bounds(&mut cx, window, "status");
    cx.update_window(window, |_, window, cx| window.dispatch_action(Box::new(ShowFiles), cx))
        .unwrap();
    cx.run_until_parked();
    for (colors, name) in THEMES {
        set_colors(&mut cx, window, colors);
        let panel = bounds(&mut cx, window, "left-panel");
        let [folder, front, other] = [0usize, 1, 2].map(|ix| bounds(&mut cx, window, ("file", ix)));
        let image = picture(&mut cx, window, &format!("files-{name}"));
        for row in [folder, front, other] {
            assert!(
                row.left() >= panel.left() && row.right() <= panel.right(),
                "{name}: {row:?}"
            );
            let background = color_at(&image, row.right() - px(20.), row.center().y);
            let drawn = ink(&image, row, background);
            assert!(drawn > 30, "{name}: {drawn} pixels of ink");
        }
    }
}

/// The boxes, the buttons and the lines of a search are drawn, in the colors of every theme.
#[test]
fn the_results_of_a_search_are_drawn_in_every_theme() {
    let mut cx = context();
    let scratch = Scratch::new();
    let program = scratch.0.join("cws").join("cws.bas");
    let army = scratch.0.join("cws").join("army.bm");
    std::fs::create_dir_all(program.parent().unwrap()).unwrap();
    std::fs::write(&program, "Supply = 1: PRINT Supply\n").unwrap();
    std::fs::write(army, "' supply\nCALL MoveArmy\n").unwrap();
    let (window, ide) = open_with(&mut cx, &scratch, |setup| setup.files.push(program));
    bounds(&mut cx, window, "status");
    for step in 0..3 {
        cx.update_window(window, |_, window, cx| match step {
            0 => window.dispatch_action(Box::new(FindInFiles), cx),
            1 => window.input("supply", cx),
            _ => window.press("enter", cx),
        })
        .unwrap();
        cx.run_until_parked();
        bounds(&mut cx, window, "status");
    }
    // The keys go to the code, so that no cursor blinks in the box.
    cx.update_window(window, |_, window, cx| {
        ide.update(cx, |ide, cx| {
            gpui_kit::Focusable::focus_handle(ide.editor(), cx).focus(window, cx)
        })
    })
    .unwrap();
    for (colors, name) in THEMES {
        set_colors(&mut cx, window, colors);
        let panel = bounds(&mut cx, window, "bottom-panel");
        let ids = ["match-case", "whole-word", "find-place", "replace-found", "find-title"];
        let mut parts: Vec<_> = ids.iter().map(|id| bounds(&mut cx, window, *id)).collect();
        parts.extend([0usize, 1].map(|ix| bounds(&mut cx, window, ("use", ix))));
        let image = picture(&mut cx, window, &format!("find-{name}"));
        for part in parts {
            assert!(
                part.left() >= panel.left() && part.right() <= panel.right() && part.bottom() <= panel.bottom(),
                "{name}: {part:?}"
            );
            let background = color_at(&image, part.left() + px(1.), part.center().y);
            let drawn = ink(&image, part, background);
            assert!(drawn > 30, "{name}: {drawn} pixels of ink");
        }
    }
}

/// Every theme, with its name in the pictures.
const THEMES: [(Colors, &str); 3] = [
    (Colors::Light, "light"),
    (Colors::Dark, "dark"),
    (Colors::ClassicBlue, "blue"),
];

/// Shows the window in these colors.
fn set_colors(cx: &mut HeadlessAppContext, window: AnyWindowHandle, colors: Colors) {
    cx.update_window(window, |_, window, cx| {
        let settings = Settings {
            colors,
            ..Settings::default()
        };
        crate::look::apply(&settings, window.appearance(), cx);
        Theme::global_mut(cx).mono_font_family = CODE_FONT.into();
        window.refresh();
    })
    .unwrap();
    cx.run_until_parked();
    bounds(cx, window, "status");
}

/// Where the mark of a row of the code is drawn: left of the line numbers.
fn mark(cx: &mut HeadlessAppContext, ide: &Entity<Ide>, row: usize) -> Bounds<Pixels> {
    let row = cx.update(|cx| ide.read(cx).editor().read(cx).row_bounds(row).expect("in view"));
    Bounds::new(row.origin, size(row.size.height, row.size.height))
}

/// The line that runs next, the call that has not returned, the call stack and the values are drawn in every theme.
#[test]
fn a_stop_is_drawn_in_every_theme() {
    let mut cx = context();
    let scratch = Scratch::new();
    let program = scratch.0.join("game.bas");
    let code = "x = 21\nshow x\nEND\n\nSUB show (n)\n  total = n * 2\n  PRINT total\nEND SUB\n";
    std::fs::write(&program, code).unwrap();
    let (client, debugger) = StandIn::client();
    let (window, ide) = open_with(&mut cx, &scratch, |setup| {
        setup.files.push(program.clone());
        setup.debugger = Some(Rc::new(move || client.clone()));
    });
    // What the cursor's own line looks like, for the difference.
    let cursor_line = THEMES.map(|(colors, name)| {
        set_colors(&mut cx, window, colors);
        let image = picture(&mut cx, window, &format!("cursor-{name}"));
        let first = mark(&mut cx, &ide, 0);
        color_at(&image, first.right() + px(400.), first.center().y)
    });
    let place = json!({ "path": program });
    let frames = json!({ "stackFrames": [
        { "id": 100, "name": "SUB show", "line": 7, "source": place },
        { "id": 200, "name": "Main module", "line": 2, "source": place },
    ] });
    debugger.answer("stackTrace", move |_| Ok(frames.clone()));
    let total = with_values(&debugger, 21);
    let built = Built {
        executable: Some(scratch.0.join("game.exe")),
        messages: Vec::new(),
        output: String::new(),
    };
    cx.update_window(window, |_, window, cx| {
        ide.update(cx, |ide, cx| ide.debug_built(built, First::Breakpoint, window, cx));
    })
    .unwrap();
    cx.run_until_parked();
    let stopped = json!({ "reason": "breakpoint", "threadId": 7 });
    debugger.event("stopped", stopped.clone());
    cx.run_until_parked();
    // At the second stop a value has changed.
    *total.lock().unwrap() = 42;
    debugger.event("stopped", stopped);
    cx.run_until_parked();
    bounds(&mut cx, window, "status");
    cx.update_window(window, |_, window, cx| window.click(("open-value", 4usize), cx))
        .unwrap();
    cx.run_until_parked();
    for (frame, row, what) in [(0usize, 6, "stop"), (1, 1, "call")] {
        bounds(&mut cx, window, "status");
        cx.update_window(window, |_, window, cx| window.click(("frame", frame), cx))
            .unwrap();
        cx.run_until_parked();
        let left = bounds(&mut cx, window, "left-panel");
        assert_eq!(
            left.size.width,
            px(280.),
            "both side panels opened at once, each at its own size"
        );
        let close = bounds(&mut cx, window, "close-left");
        assert!(close.right() <= left.right(), "the ✕ is in the panel: {close:?}");
        for ((colors, name), cursor_line) in THEMES.into_iter().zip(cursor_line) {
            set_colors(&mut cx, window, colors);
            let image = picture(&mut cx, window, &format!("{what}-{name}"));
            let marked = mark(&mut cx, &ide, row);
            let text = |cx: &mut HeadlessAppContext, row| {
                cx.update(|cx| {
                    let state = ide.read(cx).editor().read(cx);
                    let end = state.text().line_end_offset(row);
                    state.range_to_bounds(&(end..end)).expect("in view").right()
                })
            };
            let (y, x) = (marked.center().y, text(&mut cx, row) + px(40.));
            let (band, plain) = (color_at(&image, x, y), color_at(&image, x, y + marked.size.height));
            for (other, says) in [(plain, "an empty line"), (cursor_line, "the cursor's line")] {
                let differs: u32 = band.iter().zip(other).map(|(a, b)| u32::from(a.abs_diff(b))).sum();
                assert!(differs > 24, "{what}, {name}: {band:?} is like {says}, {other:?}");
            }
            let drawn = ink(&image, marked, band);
            assert!(drawn > 30, "{what}, {name}: {drawn} pixels of ink");
        }
    }
}

#[test]
fn a_failed_build_draws_its_problem_from_the_left_of_the_bottom_panel() {
    let mut cx = context();
    let scratch = Scratch::new();
    let (window, ide) = open(&mut cx, &scratch);
    let message = Message {
        file: "program.bas".into(),
        line: 3,
        column: 7,
        severity: Severity::Error,
        text: "expected an expression".into(),
    };
    cx.update_window(window, |_, window, cx| {
        ide.update(cx, |ide, cx| {
            ide.finish_build(
                Built {
                    executable: None,
                    messages: vec![message],
                    output: "program.bas:3:7: error: expected an expression\n".into(),
                },
                window,
                cx,
            )
        })
    })
    .unwrap();
    cx.run_until_parked();

    let panel = bounds(&mut cx, window, "bottom-panel");
    let problem = bounds(&mut cx, window, ("problem", 0usize));
    let image = picture(&mut cx, window, "failed-build");
    let again = cx.capture_screenshot(window).unwrap();
    assert!(image == again, "the same window draws the same picture");

    assert!(
        (panel.size.height - px(200.)).abs() <= px(2.),
        "the bottom panel opens 200 px high, not {:?}",
        panel.size.height
    );
    assert!(
        problem.left() - panel.left() <= px(16.),
        "the problem starts at the panel's left, not {:?} in",
        problem.left() - panel.left()
    );
    // The panel's background, sampled at its right end, where nothing is drawn.
    let background = color_at(&image, panel.right() - px(40.), panel.bottom() - px(20.));
    let drawn = ink(&image, problem, background);
    assert!(drawn > 50, "the problem's text is drawn: {drawn} pixels of ink");
}
