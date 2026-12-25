//! The bridge against a stand-in for derisk.

use std::io::{BufRead, BufReader, Write};
use std::thread;
use std::time::Duration;

use app_windows_protocol::{ActivateMenu, Menu, Message};
use crossbeam_channel::unbounded;
use serde_json::{json, Value};

use super::jobs::find;
use super::{connect_to, Place, Register};
use crate::link::Link;

#[test]
fn finds_the_focused_window_of_the_app() {
    let state = json!({"windows": [
        {"id": 1, "app_id": "macos.com.apple.TextEdit", "title": "A", "focused": false},
        {"id": 2, "app_id": "foot", "title": "~", "focused": false},
        {"id": 3, "app_id": "macos.com.apple.TextEdit", "title": "B", "focused": true},
    ]});
    assert_eq!(find(&state, "macos.com.apple.TextEdit", "A"), Some(3));
    assert_eq!(find(&state, "macos.com.apple.Safari", "A"), None);
    let unfocused = json!({"windows": [
        {"id": 1, "app_id": "macos.com.apple.TextEdit", "title": "A", "focused": false},
        {"id": 4, "app_id": "macos.com.apple.TextEdit", "title": "B", "focused": false},
    ]});
    assert_eq!(find(&unfocused, "macos.com.apple.TextEdit", "B"), Some(4));
}

#[test]
fn menus_go_to_derisk_and_picks_come_back() {
    let dir = std::env::temp_dir().join(format!("app-windows-derisk-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("agent.sock");
    let listener = std::os::unix::net::UnixListener::bind(&path).unwrap();
    // A stand-in for derisk: answers state, takes the menus, then
    // reports a pick of the first item.
    let fake = thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        let mut out = stream.try_clone().unwrap();
        let mut lines = BufReader::new(stream).lines();
        let state: Value = serde_json::from_str(&lines.next().unwrap().unwrap()).unwrap();
        assert_eq!(state["method"], "state");
        writeln!(out, "{}", json!({"ok": true, "result": {"windows": [
            {"id": 9, "app_id": "macos.com.apple.TextEdit", "title": "Untitled", "focused": true}
        ]}}))
        .unwrap();
        let menus: Value = serde_json::from_str(&lines.next().unwrap().unwrap()).unwrap();
        assert_eq!(menus["method"], "register_menu");
        assert_eq!(menus["window"], 9);
        assert_eq!(menus["menus"][0]["title"], "File");
        writeln!(
            out,
            "{}",
            json!({"event": "menu", "window": 9, "item": "0/0"})
        )
        .unwrap();
        writeln!(out, "{}", json!({"ok": true, "result": null})).unwrap();
    });
    let (tx, rx) = unbounded();
    let link = Link::for_test(tx);
    let bridge = connect_to(&path, link).expect("connects to the stand-in");
    bridge.register(Register {
        window: 5,
        app_id: "macos.com.apple.TextEdit".into(),
        title: "Untitled".into(),
        menus: vec![Menu {
            title: "File".into(),
            entries: vec![],
        }],
    });
    let picked = rx.recv_timeout(Duration::from_secs(5)).unwrap();
    assert_eq!(
        picked,
        Message::ActivateMenu(ActivateMenu {
            window: 5,
            item: "0/0".into()
        })
    );
    drop(bridge);
    fake.join().unwrap();
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_window_floats_then_tiles() {
    let dir = std::env::temp_dir().join(format!("app-windows-place-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("agent.sock");
    let listener = std::os::unix::net::UnixListener::bind(&path).unwrap();
    // derisk is asked for its state once, then to float the window and
    // to tile it again, by the id it found.
    let fake = thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        let mut out = stream.try_clone().unwrap();
        let mut lines = BufReader::new(stream).lines();
        let mut next =
            || -> Value { serde_json::from_str(&lines.next().unwrap().unwrap()).unwrap() };
        assert_eq!(next()["method"], "state");
        writeln!(out, "{}", json!({"ok": true, "result": {"windows": [
            {"id": 4, "app_id": "macos.com.apple.calculator", "title": "Calculator", "focused": true}
        ]}}))
        .unwrap();
        let mut actions = Vec::new();
        for _ in 0..2 {
            let dispatch = next();
            assert_eq!(dispatch["method"], "dispatch");
            assert_eq!(dispatch["actions"][0]["window"], 4);
            actions.push(
                dispatch["actions"][0]["action"]
                    .as_str()
                    .unwrap()
                    .to_owned(),
            );
            writeln!(out, "{}", json!({"ok": true, "result": null})).unwrap();
        }
        actions
    });
    let (tx, _rx) = unbounded();
    let bridge = connect_to(&path, Link::for_test(tx)).expect("connects to the stand-in");
    for tile in [false, true] {
        bridge.place(Place {
            window: 7,
            app_id: "macos.com.apple.calculator".into(),
            title: "Calculator".into(),
            tile,
        });
    }
    assert_eq!(fake.join().unwrap(), ["float", "tile"]);
    drop(bridge);
    std::fs::remove_dir_all(dir).unwrap();
}
