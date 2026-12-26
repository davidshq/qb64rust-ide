//! Tests of the Help tab. They follow the scenarios of the OpenSpec change `help-and-learning`, on the fixture of
//! `window_tests.rs` and the small book of `book.rs`'s tests.

use std::path::PathBuf;

use gpui_kit::test::TestWindowExt;
use gpui_kit::{Modifiers, TestAppContext, VisualTestContext, point, px};
use serde_json::json;

use crate::book::tests::fill;
use crate::lsp_client::StandIn;
use crate::window_tests::Fixture;

/// Gives the window the small book.
fn with_book(fixture: &Fixture, cx: &mut TestAppContext) {
    fill(&fixture.scratch.0.join("docs"));
    let entries = fixture.scratch.0.join("docs/reference/entries");
    fixture.with(cx, |window, cx| {
        fixture
            .ide
            .update(cx, |ide, cx| ide.set_reference(&entries, window, cx));
    });
}

/// A window with the small book.
fn open(cx: &mut TestAppContext) -> Fixture {
    let fixture = Fixture::open(cx);
    with_book(&fixture, cx);
    fixture
}

/// The page's text.
fn page(fixture: &Fixture, cx: &mut TestAppContext) -> String {
    fixture.text_in(cx, "help-page")
}

/// What the Help panel shows, by its name.
fn title(fixture: &Fixture, cx: &mut TestAppContext) -> String {
    fixture.label(cx, "help-panel")
}

/// Clicks the start of the painted text that starts with `text`.
fn click_text(fixture: &Fixture, cx: &mut TestAppContext, text: &str) {
    let at = fixture.with(cx, |window, _| {
        let texts = gpui_kit::base::test_support::texts(window);
        let found = texts.iter().find(|painted| painted.text().starts_with(text));
        let bounds = found.unwrap_or_else(|| panic!("{text} is not painted")).bounds();
        point(bounds.left() + px(4.), bounds.top() + px(8.))
    });
    VisualTestContext::from_window(fixture.window.into(), cx).simulate_click(at, Modifiers::none());
    cx.run_until_parked();
}

/// Clicks a button.
fn click(fixture: &Fixture, cx: &mut TestAppContext, id: &'static str) {
    fixture.with(cx, |window, cx| window.click(id, cx));
    cx.run_until_parked();
}

/// Follows a link of the page shown, as a click on it does.
fn follow(fixture: &Fixture, cx: &mut TestAppContext, link: &str) {
    fixture.with(cx, |window, cx| {
        fixture.ide.update(cx, |ide, cx| ide.follow_link(link, window, cx));
    });
    cx.run_until_parked();
}

/// A window with the small book, a compiler that builds nothing, and the first chapter shown.
fn at_first_chapter(cx: &mut TestAppContext) -> Fixture {
    let fixture = open(cx);
    fixture.choose(cx, "Help", "Contents");
    follow(&fixture, cx, "guide/tutorial/01-first.md");
    fixture
}

/// The file that the last build was of.
fn built(fixture: &Fixture, cx: &mut TestAppContext) -> PathBuf {
    let built = cx.update(|cx| fixture.ide.read(cx).built().map(PathBuf::from));
    built.expect("something was built")
}

// The contents, the index and the pages.

#[gpui_kit::test]
fn the_contents_open_from_the_menu_and_a_click_goes_to_a_page_and_back(cx: &mut TestAppContext) {
    let fixture = open(cx);
    fixture.choose(cx, "Help", "Contents");
    assert_eq!(title(&fixture, cx), "Contents");
    click_text(&fixture, cx, "Every word, A to Z");
    assert_eq!(title(&fixture, cx), "Every word, A to Z");
    assert!(page(&fixture, cx).contains("_PUTIMAGE"));
    let back = |fixture: &Fixture, cx: &mut TestAppContext, id: &'static str| {
        fixture.with(cx, |window, _| window.find(id).disabled())
    };
    assert_eq!(back(&fixture, cx, "help-forward"), Some(true));
    click(&fixture, cx, "help-back");
    assert_eq!(title(&fixture, cx), "Contents");
    assert_eq!(
        back(&fixture, cx, "help-back"),
        Some(true),
        "there is no page before it"
    );
    click(&fixture, cx, "help-forward");
    assert_eq!(title(&fixture, cx), "Every word, A to Z");
    // The keys do the same while the panel has them.
    click(&fixture, cx, "help-contents");
    fixture.press(cx, "alt-left");
    assert_eq!(title(&fixture, cx), "Contents", "the keys are in the code");
    fixture.choose(cx, "Help", "Search the Help…");
    fixture.press(cx, "alt-left");
    assert_eq!(title(&fixture, cx), "Every word, A to Z");
}

#[gpui_kit::test]
fn the_help_tab_starts_with_the_contents(cx: &mut TestAppContext) {
    let fixture = open(cx);
    fixture.choose(cx, "File", "History of This File");
    fixture.with(cx, |window, cx| {
        window.within("right-tabs").within("tabs-inner").click(0usize, cx)
    });
    cx.run_until_parked();
    assert_eq!(title(&fixture, cx), "Contents");
    assert!(page(&fixture, cx).contains("Your first program"));
}

#[gpui_kit::test]
fn with_no_help_on_this_computer_the_contents_say_where_it_is(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    fixture.choose(cx, "Help", "Contents");
    assert!(page(&fixture, cx).contains("not found on this computer"));
    follow(&fixture, cx, "https://example.org/guide");
    assert_eq!(cx.opened_url().as_deref(), Some("https://example.org/guide"));
}

#[gpui_kit::test]
fn the_page_of_the_word_comes_from_the_book_and_can_be_left(cx: &mut TestAppContext) {
    let (client, server) = StandIn::client();
    server.answer(
        "qb64rust/helpPage",
        json!({ "url": "https://example.org/docs/reference/print/" }),
    );
    let fixture = Fixture::open_with(cx, Some(client));
    with_book(&fixture, cx);
    fixture.click_code(cx);
    fixture.press(cx, "f1");
    assert_eq!(title(&fixture, cx), "PRINT");
    let text = page(&fixture, cx);
    assert!(text.contains("Writes"), "{text}");
    assert!(!text.contains("src:"), "{text}");
    // A link to a heading of another page.
    follow(&fixture, cx, "../chapters/file-io.md#opening-a-file");
    assert_eq!(title(&fixture, cx), "Files");
}

#[gpui_kit::test]
fn f1_on_no_word_opens_the_contents(cx: &mut TestAppContext) {
    let (client, server) = StandIn::client();
    server.answer("qb64rust/helpPage", json!(null));
    let fixture = Fixture::open_with(cx, Some(client));
    with_book(&fixture, cx);
    fixture.click_code(cx);
    for key in ["ctrl-home", "enter", "ctrl-home", "f1"] {
        fixture.press(cx, key);
    }
    assert_eq!(title(&fixture, cx), "Contents");
}

#[gpui_kit::test]
fn the_cookbook_opens_the_contents_at_its_recipes(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    fill(&fixture.scratch.0.join("docs"));
    // Enough chapters that the recipes are far below the top.
    let chapters: String = (1..200).map(|n| format!("{n}. Chapter\n")).collect();
    let guide =
        format!("# The guide\n\n## The tutorial\n\n{chapters}\n## The cookbook\n\n- [Read a file](cookbook/read.md)\n");
    fixture.write("docs/guide/README.md", guide);
    let entries = fixture.scratch.0.join("docs/reference/entries");
    fixture.with(cx, |window, cx| {
        fixture
            .ide
            .update(cx, |ide, cx| ide.set_reference(&entries, window, cx));
    });
    let top = |fixture: &Fixture, cx: &mut TestAppContext| {
        fixture.with(cx, |window, _| {
            let panel = window.find("help-panel").bounds();
            let texts = gpui_kit::base::test_support::texts(window);
            let heading = texts.iter().find(|text| text.text() == "The cookbook");
            heading.is_some_and(|heading| panel.intersects(&heading.bounds()))
        })
    };
    fixture.choose(cx, "Help", "Contents");
    assert!(!top(&fixture, cx), "the recipes are below what is seen");
    fixture.choose(cx, "Help", "Cookbook");
    // It scrolls while a frame is drawn.
    fixture.with(cx, |_, _| ());
    cx.run_until_parked();
    assert!(top(&fixture, cx), "the recipes are in sight");
}

// The search.

#[gpui_kit::test]
fn a_search_lists_words_and_pages_and_enter_opens_the_first(cx: &mut TestAppContext) {
    let fixture = open(cx);
    fixture.choose(cx, "Help", "Search the Help…");
    fixture.with(cx, |window, cx| window.input("read", cx));
    cx.run_until_parked();
    assert_eq!(title(&fixture, cx), "Search");
    assert!(page(&fixture, cx).contains("Read a file"), "{}", page(&fixture, cx));
    fixture.with(cx, |window, cx| window.input(" each", cx));
    cx.run_until_parked();
    let text = page(&fixture, cx);
    assert!(text.contains("read each line"), "{text}");
    fixture.press(cx, "enter");
    assert_eq!(title(&fixture, cx), "Read a file");
    // The search is one page to go back to, however much was typed.
    click(&fixture, cx, "help-back");
    assert_eq!(title(&fixture, cx), "Search");
    click(&fixture, cx, "help-back");
    assert_eq!(title(&fixture, cx), "Contents");
}

#[gpui_kit::test]
fn a_search_for_nothing_known_says_so(cx: &mut TestAppContext) {
    let fixture = open(cx);
    fixture.choose(cx, "Help", "Search the Help…");
    fixture.with(cx, |window, cx| window.input("zzz", cx));
    cx.run_until_parked();
    assert!(page(&fixture, cx).contains("Nothing in the help has this."));
    fixture.press(cx, "enter");
    assert_eq!(title(&fixture, cx), "Search");
}

// The examples.

#[gpui_kit::test]
fn an_example_runs_from_a_folder_of_its_own(cx: &mut TestAppContext) {
    let fixture = at_first_chapter(cx);
    let files = fixture.files(cx);
    click_text(&fixture, cx, "▶ Run this example");
    let file = built(&fixture, cx);
    assert!(
        file.ends_with("examples/01-first-1/01-first-1.bas"),
        "{}",
        file.display()
    );
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "PRINT \"Hello!\"\nEND\n");
    assert!(!file.with_file_name("qb64rust.toml").exists());
    assert_eq!(fixture.files(cx), files, "no tab opens");
    // Without a compiler the status line says why nothing starts.
    assert!(fixture.label(cx, "status").contains("QB64RUST"));
}

#[gpui_kit::test]
fn an_example_of_a_topic_guide_runs_in_the_edition_next(cx: &mut TestAppContext) {
    let fixture = open(cx);
    fixture.choose(cx, "Help", "Contents");
    follow(&fixture, cx, "guide/topics/sound.md");
    follow(&fixture, cx, "help:run/0");
    let project = built(&fixture, cx).with_file_name("qb64rust.toml");
    assert_eq!(
        std::fs::read_to_string(project).unwrap(),
        "[project]\nedition = \"next\"\n"
    );
}

#[gpui_kit::test]
fn an_example_goes_under_the_line_of_the_cursor_and_undo_takes_it_out(cx: &mut TestAppContext) {
    let fixture = at_first_chapter(cx);
    fixture.open_file(cx, "game.bas", "CLS\nx = 1\n");
    fixture.click_code(cx);
    fixture.press(cx, "ctrl-home");
    follow(&fixture, cx, "help:put/0");
    assert_eq!(fixture.code(cx), "CLS\nPRINT \"Hello!\"\nEND\nx = 1\n");
    assert_eq!(fixture.cursor(cx), (2, 1));
    let status = fixture.label(cx, "status");
    assert!(status.contains("game.bas"), "{status}");
    // The keys are in the code.
    fixture.press(cx, "ctrl-z");
    assert_eq!(fixture.code(cx), "CLS\nx = 1\n");
}

#[gpui_kit::test]
fn an_example_fills_an_empty_line(cx: &mut TestAppContext) {
    let fixture = at_first_chapter(cx);
    fixture.open_file(cx, "game.bas", "CLS\n\nx = 1\n");
    fixture.click_code(cx);
    fixture.press(cx, "ctrl-home");
    fixture.press(cx, "down");
    follow(&fixture, cx, "help:put/0");
    assert_eq!(fixture.code(cx), "CLS\nPRINT \"Hello!\"\nEND\nx = 1\n");
}

#[gpui_kit::test]
fn an_example_opens_as_a_new_program(cx: &mut TestAppContext) {
    let fixture = at_first_chapter(cx);
    fixture.open_file(cx, "game.bas", "CLS\n");
    follow(&fixture, cx, "help:open/0");
    assert_eq!(fixture.files(cx), "game.bas [Untitled*]");
    assert_eq!(fixture.code(cx), "PRINT \"Hello!\"\nEND\n");
    follow(&fixture, cx, "../topics/sound.md");
    follow(&fixture, cx, "help:open/0");
    let status = fixture.label(cx, "status");
    assert!(status.contains("qb64rust.toml"), "{status}");
}
