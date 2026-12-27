//! Tests of the files that Windows hands to the IDE. They follow the scenarios of the spec `opening-from-windows`, on the
//! fixture of `window_tests.rs`. How two IDEs agree on a request is tested in `opening.rs`.

use std::path::PathBuf;

use gpui_kit::TestAppContext;
use serde_json::json;
use smol::channel::{Sender, unbounded};

use crate::lsp_client::StandIn;
use crate::opening::{claim, watch};
use crate::window_tests::{Fixture, Scratch};

/// Writes a program in the scratch folder.
fn program(scratch: &Scratch, name: &str) -> PathBuf {
    let path = scratch.0.join(name);
    std::fs::write(&path, format!("PRINT \"{name}\"\n")).unwrap();
    path
}

/// A window with `a.bas` open, and the end that sends it requests.
fn running(cx: &mut TestAppContext) -> (Fixture, Sender<Vec<PathBuf>>) {
    let (send, requests) = unbounded();
    let scratch = Scratch::new();
    let a = program(&scratch, "a.bas");
    let fixture = Fixture::open_named(cx, scratch, None, vec![a], Some(requests));
    (fixture, send)
}

#[gpui_kit::test]
fn a_file_named_at_the_start_opens_beside_the_session(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    fixture.open_file(cx, "a.bas", "CLS\n");
    let b = fixture.write("b.bas", "PRINT 2\n");
    let fixture = fixture.restart_named(cx, vec![b]);
    assert_eq!(fixture.files(cx), "a.bas [b.bas]");
    assert_eq!(fixture.code(cx), "PRINT 2\n");
}

#[gpui_kit::test]
fn a_file_named_at_the_first_start_takes_the_place_of_the_first_program(cx: &mut TestAppContext) {
    let (fixture, _send) = running(cx);
    assert_eq!(fixture.files(cx), "[a.bas]");
}

#[gpui_kit::test]
fn a_file_of_the_session_is_not_opened_twice(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    let a = fixture.open_file(cx, "a.bas", "CLS\n");
    fixture.open_file(cx, "b.bas", "CLS\n");
    let fixture = fixture.restart_named(cx, vec![a]);
    assert_eq!(fixture.files(cx), "[a.bas] b.bas");
}

#[gpui_kit::test]
fn a_file_that_is_not_there_is_named_in_the_status_line(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx);
    fixture.open_file(cx, "a.bas", "CLS\n");
    let b = fixture.write("b.bas", "CLS\n");
    let gone = fixture.scratch.0.join("gone.bas");
    let fixture = fixture.restart_named(cx, vec![gone, b]);
    assert_eq!(fixture.files(cx), "a.bas [b.bas]");
    let status = fixture.label(cx, "status");
    assert!(status.contains("gone.bas was not found"), "{status}");
}

/// The server is asked about each file before it is shown, and the last one named is still the one in front.
#[gpui_kit::test]
fn the_last_file_named_is_in_front(cx: &mut TestAppContext) {
    let (client, server) = StandIn::client();
    server.answer("qb64rust/declaredEncoding", json!(null));
    let scratch = Scratch::new();
    let files = ["a.bas", "b.bas", "c.bas"].map(|name| program(&scratch, name));
    let fixture = Fixture::open_named(cx, scratch, Some(client), files.to_vec(), None);
    assert_eq!(fixture.files(cx), "a.bas b.bas [c.bas]");
}

#[gpui_kit::test]
fn a_running_ide_opens_what_it_is_handed(cx: &mut TestAppContext) {
    let (fixture, send) = running(cx);
    for name in ["b.bas", "c.bas", "d.bas"] {
        send.try_send(vec![program(&fixture.scratch, name)]).unwrap();
    }
    cx.run_until_parked();
    assert_eq!(fixture.files(cx), "a.bas b.bas c.bas [d.bas]");
    // One that is open comes to the front.
    send.try_send(vec![fixture.scratch.0.join("b.bas")]).unwrap();
    cx.run_until_parked();
    assert_eq!(fixture.files(cx), "a.bas [b.bas] c.bas d.bas");
}

/// A request written by another IDE reaches the window through the folder.
#[gpui_kit::test]
fn a_request_in_the_folder_opens_a_tab(cx: &mut TestAppContext) {
    let (fixture, send) = running(cx);
    let data = fixture.scratch.0.join("data");
    let b = program(&fixture.scratch, "b.bas");
    let requests = watch(&data);
    assert!(crate::opening::hand_over(
        &data,
        &[b],
        std::time::Duration::from_secs(20)
    ));
    send.try_send(smol::block_on(requests.recv()).unwrap()).unwrap();
    cx.run_until_parked();
    assert_eq!(fixture.files(cx), "a.bas [b.bas]");
    assert!(claim(&data).is_empty());
}
