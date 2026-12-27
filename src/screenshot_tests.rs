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

use gpui_kit::assets::Assets;
use gpui_kit::component::Theme;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AnyWindowHandle, AppContext, Bounds, Entity, HeadlessAppContext, Pixels, PlatformHeadlessRenderer, WindowBounds,
    WindowOptions, px, size,
};
use image::RgbaImage;

use crate::app::Ide;
use crate::compiler::{Built, Message, Severity};
use crate::session::Session;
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
    let setup = Setup {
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
    };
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
