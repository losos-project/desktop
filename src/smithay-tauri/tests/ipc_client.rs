use serde::Serialize;
use serde_json::{Value, json};
use smithay_tauri::ipc::{Command, Event, Reply, WindowInfo, decode_request, encode_line};
use smithay_tauri::ipc_client::IpcClient;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use tempfile::tempdir;

fn window(id: u64, focused: bool) -> WindowInfo {
    WindowInfo {
        id,
        app_id: Some("foot".to_string()),
        title: Some("Terminal".to_string()),
        focused,
        x: 10,
        y: 20,
        width: 800,
        height: 600,
    }
}

fn windows_result() -> Value {
    serde_json::to_value([window(1, true), window(2, false)]).expect("windows encode")
}

fn write_line<T: Serialize>(stream: &mut UnixStream, value: &T) {
    let line = encode_line(value).expect("value encodes");
    stream.write_all(line.as_bytes()).expect("write line");
    stream.flush().expect("flush line");
}

fn serve_calls(mut stream: UnixStream) {
    let mut reader = BufReader::new(stream.try_clone().expect("clone call stream"));

    loop {
        let mut line = String::new();
        let read = reader.read_line(&mut line).expect("read request");
        if read == 0 {
            return;
        }

        let line = line.trim();
        if line.is_empty() {
            continue;
        }

        let request = decode_request(line).expect("request decodes");
        match request.command {
            Command::Windows => {
                write_line(
                    &mut stream,
                    &Event::WindowOpened {
                        window: window(99, false),
                    },
                );
                write_line(
                    &mut stream,
                    &Reply::Ok {
                        id: request.id,
                        ok: windows_result(),
                    },
                );
            }
            Command::Focus { window: id } => {
                write_line(
                    &mut stream,
                    &Reply::Error {
                        id: request.id,
                        error: format!("window {id} not found"),
                    },
                );
            }
            other => panic!("unexpected command: {other:?}"),
        }
    }
}

fn serve_subscription(mut stream: UnixStream) {
    let mut reader = BufReader::new(stream.try_clone().expect("clone subscribe stream"));
    let mut line = String::new();
    reader.read_line(&mut line).expect("read subscribe request");

    let request = decode_request(line.trim()).expect("subscribe request decodes");
    assert!(matches!(request.command, Command::Subscribe));

    write_line(
        &mut stream,
        &Reply::Ok {
            id: request.id,
            ok: Value::Null,
        },
    );

    let events = [
        Event::WindowOpened {
            window: window(3, true),
        },
        Event::FocusChanged { id: Some(3) },
        Event::WindowClosed { id: 3 },
    ];

    for event in events {
        write_line(&mut stream, &event);
    }
}

fn serve(listener: UnixListener) {
    let (stream, _) = listener.accept().expect("first connection");
    serve_calls(stream);

    let (stream, _) = listener.accept().expect("subscription connection");
    serve_subscription(stream);
}

#[test]
fn calls_and_subscriptions_round_trip() {
    let dir = tempdir().expect("tempdir");
    let path = dir.path().join("ipc.sock");
    let listener = UnixListener::bind(&path).expect("bind socket");
    let server = std::thread::spawn(move || serve(listener));

    {
        let mut client = IpcClient::connect(&path).expect("connect");
        let windows = client.call(Command::Windows).expect("windows call");
        assert_eq!(windows, windows_result());

        let error = client
            .call(Command::Focus { window: 7 })
            .expect_err("focus fails");
        assert_eq!(error.to_string(), "window 7 not found");
    }

    let events: Vec<Value> = IpcClient::subscribe(&path)
        .expect("subscribe")
        .map(|event| event.expect("event value"))
        .collect();

    assert_eq!(
        events,
        vec![
            json!({
                "event": "window_opened",
                "window": {
                    "id": 3,
                    "app_id": "foot",
                    "title": "Terminal",
                    "focused": true,
                    "x": 10,
                    "y": 20,
                    "width": 800,
                    "height": 600,
                },
            }),
            json!({"event": "focus_changed", "id": 3}),
            json!({"event": "window_closed", "id": 3}),
        ]
    );

    server.join().expect("server joins");
}
