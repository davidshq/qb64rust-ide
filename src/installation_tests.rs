//! Tests of the pages about the IDE itself. They follow the scenarios of the specs `health-check` and `new-version`, on
//! the fixture of `window_tests.rs`. What the checks find is tested in `health.rs` and `new_version.rs`.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use gpui_kit::TestAppContext;

use crate::health::made_for;
use crate::health::tests::{EndBuild, StandIns};
use crate::new_version::{RELEASES, Version};
use crate::window_tests::{Fixture, Scratch};

/// A window with a compiler whose parts all work, and what ends its small build.
fn installed(cx: &mut TestAppContext) -> (Fixture, Arc<StandIns>, EndBuild) {
    let (probes, end) = StandIns::working();
    let probes = Arc::new(probes);
    let fixture = Fixture::open_probed(cx, Scratch::new(), probes.clone());
    cx.update(|cx| {
        fixture
            .ide
            .update(cx, |ide, _| ide.set_compiler("C:/ide/qb64rust/qb64rust.exe".into()));
    });
    // The menus are made again in the next frame, since Run can be chosen now.
    fixture.with(cx, |_, _| ());
    cx.run_until_parked();
    (fixture, probes, end)
}

/// The text of the page beside the code.
fn page(fixture: &Fixture, cx: &mut TestAppContext) -> String {
    fixture.text_in(cx, "help-page")
}

#[gpui_kit::test]
fn the_build_comes_last_and_the_code_can_be_typed_in_meanwhile(cx: &mut TestAppContext) {
    let (fixture, probes, end) = installed(cx);
    let files = fixture.files(cx);
    fixture.choose(cx, "Help", "Check the Installation");
    let text = page(&fixture, cx);
    assert!(text.contains("Compiler: works"), "{text}");
    assert!(text.contains("A small build: running"), "{text}");
    // A second choice starts no second build, and takes nothing off the page.
    fixture.choose(cx, "Help", "Check the Installation");
    assert_eq!(*probes.builds.lock().unwrap(), 1);
    assert_eq!(page(&fixture, cx), text);
    fixture.type_first(cx, "x = 1");
    assert!(fixture.code(cx).starts_with("x = 1"));
    fixture.press(cx, "ctrl-z");

    end.try_send(Ok(())).unwrap();
    cx.run_until_parked();
    let text = page(&fixture, cx);
    assert!(text.contains("A small build: works"), "{text}");
    assert_eq!(fixture.files(cx), files);
}

/// A result that comes when the user reads another page does not take that page away, and is there on the way back.
#[gpui_kit::test]
fn a_result_does_not_take_another_page_away(cx: &mut TestAppContext) {
    let (fixture, _probes, end) = installed(cx);
    fixture.choose(cx, "Help", "Check the Installation");
    fixture.choose(cx, "Help", "Contents");
    end.try_send(Ok(())).unwrap();
    cx.run_until_parked();
    assert_eq!(fixture.label(cx, "help-panel"), "Contents");
    fixture.with(cx, |window, cx| {
        use gpui_kit::test::TestWindowExt as _;
        window.click("help-back", cx);
    });
    cx.run_until_parked();
    let text = page(&fixture, cx);
    assert!(text.contains("A small build: works"), "{text}");
}

#[gpui_kit::test]
fn about_shows_the_version_of_qb64rust(cx: &mut TestAppContext) {
    let (fixture, _probes, _end) = installed(cx);
    fixture.choose(cx, "Help", "About");
    let text = page(&fixture, cx);
    assert!(text.contains(&format!("Version {}", Version::own())), "{text}");
    assert!(text.contains(&format!("QB64Rust {}", made_for())), "{text}");
}

#[gpui_kit::test]
fn github_is_asked_only_when_the_user_chooses_it(cx: &mut TestAppContext) {
    let asked = Arc::new(AtomicUsize::new(0));
    let count = asked.clone();
    let latest = Arc::new(move || {
        count.fetch_add(1, Ordering::Relaxed);
        Ok(Version::read("99.0.0"))
    });
    let fixture = Fixture::open_asking(cx, Scratch::new(), latest);
    fixture.type_first(cx, "CLS");
    fixture.choose(cx, "Help", "Contents");
    assert_eq!(asked.load(Ordering::Relaxed), 0);

    fixture.choose(cx, "Help", "Check for a New Version");
    assert_eq!(asked.load(Ordering::Relaxed), 1);
    let text = page(&fixture, cx);
    assert!(text.contains("99.0.0 is out"), "{text}");
    assert!(text.contains(&Version::own().to_string()), "{text}");
    let link = format!("{RELEASES}/tag/v99.0.0");
    fixture.with(cx, |window, cx| {
        fixture.ide.update(cx, |ide, cx| ide.follow_link(&link, window, cx));
    });
    assert_eq!(cx.opened_url(), Some(link));
}
