//! Tests of the settings, the look and the growing selection, in the whole window. A stand-in answers for the server.

use gpui_kit::component::Theme;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{TestAppContext, px};
use serde_json::{Value, json};

use crate::lsp_client::StandIn;
use crate::window_tests::{Fixture, Scratch};

/// The key named `key` with Ctrl, or Cmd on macOS.
fn ctrl(key: &str) -> String {
    format!("{}-{key}", if cfg!(target_os = "macos") { "cmd" } else { "ctrl" })
}

/// What `settings.json` holds.
fn file(fixture: &Fixture) -> Value {
    let text = std::fs::read_to_string(fixture.scratch.0.join("data/settings.json")).unwrap_or_default();
    serde_json::from_str(&text).unwrap_or_default()
}

/// Clicks a control of the form.
fn click(fixture: &Fixture, cx: &mut TestAppContext, id: &'static str) {
    fixture.with(cx, |window, cx| window.click(id, cx));
    cx.run_until_parked();
}

/// Types into one of the form's numbers, in place of what it holds, and presses Enter.
fn type_number(fixture: &Fixture, cx: &mut TestAppContext, id: &'static str, text: &str) {
    click(fixture, cx, id);
    fixture.press(cx, &ctrl("a"));
    fixture.press(cx, "backspace");
    fixture.with(cx, |window, cx| window.input(text, cx));
    fixture.press(cx, "enter");
}

/// The size of the code's text.
fn text_size(cx: &mut TestAppContext) -> gpui_kit::Pixels {
    cx.update(|cx| Theme::global(cx).mono_font_size)
}

#[gpui_kit::test]
fn the_colors_change_at_once_and_stay_after_a_restart(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    assert!(
        !cx.update(|cx| Theme::global(cx).is_dark()),
        "the test's system is light"
    );
    fixture.press(cx, &ctrl(","));
    assert_eq!(fixture.label(cx, "help-panel"), "Settings");
    click(&fixture, cx, "blue");
    let name = |cx: &mut TestAppContext| cx.update(|cx| Theme::global(cx).theme_name().to_string());
    assert_eq!(name(cx), "QB64Rust Classic Blue");
    assert_eq!(file(&fixture), json!({ "look": { "colors": "blue" } }));
    let fixture = fixture.restart_after(cx, |_| {});
    assert_eq!(name(cx), "QB64Rust Classic Blue");
    fixture.choose(cx, "File", "Settings…");
    click(&fixture, cx, "light");
    assert_eq!(name(cx), "QB64Rust Light");
}

#[gpui_kit::test]
fn the_text_grows_and_shrinks_by_keys_and_menu(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    let normal = text_size(cx);
    fixture.click_code(cx);
    fixture.press(cx, &ctrl("="));
    fixture.press(cx, &ctrl("="));
    assert_eq!(text_size(cx), normal + px(2.));
    fixture.press(cx, &ctrl("-"));
    assert_eq!(file(&fixture)["look"]["text_size"], 14);
    fixture.choose(cx, "View", "Normal Text Size");
    assert_eq!(text_size(cx), normal);
    for _ in 0..10 {
        fixture.press(cx, &ctrl("-"));
    }
    assert_eq!(text_size(cx), px(8.), "it stops at the smallest");
}

#[gpui_kit::test]
fn the_form_sets_tidying_and_the_history(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    fixture.choose(cx, "File", "Settings…");
    click(&fixture, cx, "set-tidy");
    assert_eq!(file(&fixture)["typing"]["tidy_lines"], true);
    type_number(&fixture, cx, "set-versions", "20");
    assert_eq!(file(&fixture)["history"], json!({ "versions": 20 }));
    // The rest of the form is further down.
    fixture.with(cx, |window, cx| {
        let down = gpui_kit::ScrollDelta::Pixels(gpui_kit::point(px(0.), px(-2000.)));
        window.scroll("settings", down, cx);
    });
    // What is no number changes nothing and is said beside the numbers.
    type_number(&fixture, cx, "set-megabytes", "lots");
    assert!(fixture.label(cx, "settings-wrong").contains("250 still holds"));
    type_number(&fixture, cx, "set-versions", "");
    assert_eq!(file(&fixture)["history"], json!({ "versions": null }));
    click(&fixture, cx, "set-defaults");
    assert_eq!(file(&fixture)["typing"]["tidy_lines"], false);
}

#[gpui_kit::test]
fn the_settings_close_with_esc_and_their_tab_goes(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    fixture.press(cx, &ctrl(","));
    fixture.press(cx, "escape");
    fixture.press(cx, "f1");
    assert!(!fixture.painted(cx).iter().any(|text| text == "Settings"));
}

#[gpui_kit::test]
fn a_file_with_a_mistake_is_not_written_over(cx: &mut TestAppContext) {
    let scratch = Scratch::new();
    std::fs::create_dir_all(scratch.0.join("data")).unwrap();
    std::fs::write(scratch.0.join("data/settings.json"), "{ broken").unwrap();
    let fixture = Fixture::open_in(cx, scratch, None);
    assert!(fixture.label(cx, "status").contains("could not be read"));
    fixture.press(cx, &ctrl("="));
    assert_eq!(text_size(cx), px(14.));
    assert!(fixture.label(cx, "status").contains("could not be written"));
    let text = std::fs::read_to_string(fixture.scratch.0.join("data/settings.json")).unwrap();
    assert_eq!(text, "{ broken");
}

/// A range of one line, from 0.
fn range(line: u32, from: u32, to: u32) -> Value {
    json!({ "start": { "line": line, "character": from }, "end": { "line": line, "character": to } })
}

/// The selected text.
fn selected(fixture: &Fixture, cx: &mut TestAppContext) -> String {
    cx.update(|cx| {
        let editor = fixture.ide.read(cx).editor().clone();
        editor.read(cx).selected_text().to_string()
    })
}

#[gpui_kit::test]
fn the_selection_grows_step_by_step_and_shrinks_back(cx: &mut TestAppContext) {
    let (client, server) = StandIn::client();
    let fixture = Fixture::open_with(cx, Some(client));
    fixture.open_file(cx, "a.bas", "x = a + b\nPRINT x\n");
    server.answer(
        "textDocument/selectionRange",
        json!([{
            "range": range(0, 4, 5),
            "parent": {
                "range": range(0, 4, 9),
                "parent": {
                    "range": range(0, 0, 9),
                    "parent": { "range": { "start": { "line": 0, "character": 0 }, "end": { "line": 2, "character": 0 } } },
                },
            },
        }]),
    );
    fixture.click_code(cx);
    fixture.press(cx, &ctrl("home"));
    for _ in 0..4 {
        fixture.press(cx, "right");
    }
    for expected in [
        "a",
        "a + b",
        "x = a + b",
        "x = a + b\nPRINT x\n",
        "x = a + b\nPRINT x\n",
    ] {
        fixture.press(cx, "shift-alt-right");
        assert_eq!(selected(&fixture, cx), expected);
    }
    for expected in ["x = a + b", "a + b", "a", "", ""] {
        fixture.press(cx, "shift-alt-left");
        assert_eq!(selected(&fixture, cx), expected);
    }
    // A selection by hand between the two is not undone by the second.
    fixture.press(cx, "shift-alt-right");
    fixture.press(cx, "shift-right");
    let by_hand = selected(&fixture, cx);
    fixture.press(cx, "shift-alt-left");
    assert_eq!(selected(&fixture, cx), by_hand);
}

/// The colors are asked for when a file opens and after a change.
#[gpui_kit::test]
fn the_server_is_asked_for_the_colors(cx: &mut TestAppContext) {
    let (client, server) = StandIn::client();
    let fixture = Fixture::open_with(cx, Some(client));
    fixture.open_file(cx, "a.bas", "PRINT 1\n");
    let asked = |cx: &mut TestAppContext| {
        fixture.with(cx, |_, _| {});
        cx.executor().advance_clock(std::time::Duration::from_millis(200));
        cx.run_until_parked();
        server.sent("textDocument/semanticTokens/full").len()
    };
    let first = asked(cx);
    assert!(first > 0);
    fixture.type_first(cx, "X");
    assert!(asked(cx) > first);
}
