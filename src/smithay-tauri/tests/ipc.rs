use serde_json::{Value, json};
use smithay_tauri::ipc::{
    Command, Event, OutputInfo, Reply, Request, WindowInfo, decode_request, encode_line, socket_path,
};
use std::path::{Path, PathBuf};

fn fixture() -> Value {
    let text = include_str!("fixtures/protocol.json");
    serde_json::from_str(text).expect("protocol fixture is valid JSON")
}

fn encode_value<T: serde::Serialize>(value: &T) -> Value {
    let line = encode_line(value).expect("value encodes");
    serde_json::from_str(&line).expect("encoded line is valid JSON")
}

fn window(id: u64, x: i32, y: i32, width: i32, height: i32) -> WindowInfo {
    WindowInfo {
        id,
        app_id: Some("foot".to_string()),
        title: Some("Terminal".to_string()),
        focused: true,
        x,
        y,
        width,
        height,
    }
}

#[test]
fn round_trips_every_command_variant() {
    let cases: &[(&str, Request)] = &[
        (
            r#"{"id":1,"method":"windows"}"#,
            Request {
                id: 1,
                command: Command::Windows,
            },
        ),
        (
            r#"{"id":2,"method":"outputs"}"#,
            Request {
                id: 2,
                command: Command::Outputs,
            },
        ),
        (
            r#"{"id":3,"method":"focus","params":{"window":7}}"#,
            Request {
                id: 3,
                command: Command::Focus { window: 7 },
            },
        ),
        (
            r#"{"id":4,"method":"close","params":{"window":7}}"#,
            Request {
                id: 4,
                command: Command::Close { window: 7 },
            },
        ),
        (
            r#"{"id":5,"method":"spawn","params":{"command":["foot","--title","demo"]}}"#,
            Request {
                id: 5,
                command: Command::Spawn {
                    command: vec!["foot".to_string(), "--title".to_string(), "demo".to_string()],
                },
            },
        ),
        (
            r#"{"id":6,"method":"screenshot","params":{"path":"/tmp/screenshot.png"}}"#,
            Request {
                id: 6,
                command: Command::Screenshot {
                    path: PathBuf::from("/tmp/screenshot.png"),
                },
            },
        ),
        (
            r#"{"id":7,"method":"subscribe"}"#,
            Request {
                id: 7,
                command: Command::Subscribe,
            },
        ),
        (
            r#"{"id":9,"method":"status"}"#,
            Request {
                id: 9,
                command: Command::Status,
            },
        ),
        (
            r#"{"id":8,"method":"quit"}"#,
            Request {
                id: 8,
                command: Command::Quit,
            },
        ),
    ];

    for (line, expected) in cases {
        let request = decode_request(line).expect("literal request decodes");
        assert_eq!(&request, expected);

        let encoded = encode_line(&request).expect("request encodes");
        assert!(encoded.ends_with('\n'));

        let encoded_value: Value = serde_json::from_str(&encoded).expect("encoded JSON");
        let expected_value: Value = serde_json::from_str(line).expect("literal JSON");
        assert_eq!(encoded_value, expected_value, "round trip for {line}");
    }
}

#[test]
fn rejects_unknown_methods() {
    let result = decode_request(r#"{"id":1,"method":"frobnicate"}"#);
    assert!(result.is_err());
}

#[test]
fn every_golden_request_decodes_and_matches_serde_encoding() {
    let fixture = fixture();
    let requests = fixture["requests"].as_array().expect("requests is an array");

    assert_eq!(requests.len(), 8);

    for request in requests {
        let line = serde_json::to_string(request).expect("fixture request reserializes");
        let decoded = decode_request(&line).expect("fixture request decodes");
        let encoded = encode_value(&decoded);
        assert_eq!(&encoded, request);
    }
}

#[test]
fn golden_replies_match_serde_encoding() {
    let fixture = fixture();
    let expected = fixture["replies"].as_array().expect("replies is an array");

    let replies = [
        Reply::Ok {
            id: 1,
            ok: Value::Null,
        },
        Reply::Error {
            id: 2,
            error: "window not found".to_string(),
        },
    ];

    assert_eq!(expected.len(), replies.len());

    for (reply, expected) in replies.iter().zip(expected) {
        let encoded = encode_value(reply);
        assert_eq!(&encoded, expected);
    }
}

#[test]
fn golden_events_match_serde_encoding() {
    let fixture = fixture();
    let expected = fixture["events"].as_array().expect("events is an array");

    let events = [
        Event::WindowOpened {
            window: window(3, 10, 20, 800, 600),
        },
        Event::WindowChanged {
            window: window(3, 30, 40, 700, 500),
        },
        Event::WindowClosed { id: 3 },
        Event::FocusChanged { id: Some(3) },
        Event::ShellMapped {},
    ];

    assert_eq!(expected.len(), events.len());

    for (event, expected) in events.iter().zip(expected) {
        let encoded = encode_value(event);
        assert_eq!(&encoded, expected);
    }
}

#[test]
fn focus_changed_accepts_null() {
    let event = Event::FocusChanged { id: None };
    assert_eq!(
        encode_value(&event),
        json!({"event": "focus_changed", "id": null})
    );
}

#[test]
fn output_info_uses_the_documented_field_names() {
    let output = OutputInfo {
        name: "eDP-1".to_string(),
        x: 0,
        y: 0,
        width: 1920,
        height: 1080,
        refresh_mhz: 60_000,
    };

    assert_eq!(
        encode_value(&output),
        json!({
            "name": "eDP-1",
            "x": 0,
            "y": 0,
            "width": 1920,
            "height": 1080,
            "refresh_mhz": 60000,
        })
    );
}

#[test]
fn socket_path_is_derived_from_the_wayland_socket() {
    assert_eq!(
        socket_path(Path::new("/run/user/1000"), "wayland-1"),
        PathBuf::from("/run/user/1000/smithay-tauri-wayland-1.sock")
    );
}
