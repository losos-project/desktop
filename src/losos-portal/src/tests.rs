pub(crate) mod bus;

use std::collections::HashMap;
use std::io;

use zvariant::{OwnedValue, Value};

use super::*;

#[test]
fn frames_round_trip() {
    let mut wire = Vec::new();
    write_json(
        &mut wire,
        &Request::Call {
            interface: FILE_CHOOSER.into(),
            method: "OpenFile".into(),
            signature: "osssa{sv}".into(),
            caller: None,
        },
    )
    .unwrap();
    send_stream(&mut wire, &mut &b"hello"[..]).unwrap();
    let mut input = wire.as_slice();
    let request: Request = read_json(&mut input).unwrap();
    assert!(matches!(request, Request::Call { ref method, .. } if method == "OpenFile"));
    let mut out = Vec::new();
    receive_stream(&mut input, &mut out).unwrap();
    assert_eq!(out, b"hello");
    assert_eq!(read_frame(&mut input).unwrap(), None);
}

#[test]
fn a_frame_too_large_is_refused_by_its_length() {
    let most = u32::try_from(MAX_FRAME).unwrap();
    let error = read_frame(&mut &(most + 1).to_be_bytes()[..]).unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::InvalidData);
    let mut wire = most.to_be_bytes().to_vec();
    wire.resize(4 + MAX_FRAME, 0);
    let frame = read_frame(&mut wire.as_slice()).unwrap().unwrap();
    assert_eq!(frame.len(), MAX_FRAME);
}

#[test]
fn requests_are_tagged() {
    assert_eq!(
        serde_json::to_string(&Request::Fetch { path: "/a".into() }).unwrap(),
        r#"{"op":"fetch","path":"/a"}"#
    );
    assert_eq!(
        serde_json::from_slice::<Request>(br#"{"op":"screenshot"}"#).unwrap(),
        Request::Screenshot
    );
    assert!(serde_json::from_slice::<Request>(CLOSE).is_err());
}

#[test]
fn bodies_keep_their_values() {
    let mut options: HashMap<&str, Value> = HashMap::new();
    options.insert("multiple", Value::from(true));
    let body = Body::from_fields(vec![
        Value::from(zvariant::ObjectPath::try_from("/a/b").unwrap()),
        Value::from("org.example.App"),
        Value::from(""),
        Value::from("Open"),
        Value::from(options),
    ])
    .unwrap();
    assert_eq!(body.signature, "osssa{sv}");
    let fields = body.fields().unwrap();
    assert_eq!(fields.len(), 5);
    assert_eq!(
        String::try_from(fields[3].try_clone().unwrap()).unwrap(),
        "Open"
    );
}

#[test]
fn responses_carry_their_uris() {
    let mut results = HashMap::new();
    results.insert(
        "uris".to_owned(),
        OwnedValue::try_from(Value::from(vec!["file:///home/a/x%20y.txt"])).unwrap(),
    );
    let body = response_body(0, results).unwrap();
    assert_eq!(body.signature, "ua{sv}");
    let (code, results) = response(&body).unwrap();
    assert_eq!(code, 0);
    let uris = result_uris(&results);
    assert_eq!(uris, ["file:///home/a/x%20y.txt"]);
    assert_eq!(
        path_from_uri(&uris[0]).unwrap(),
        std::path::Path::new("/home/a/x y.txt")
    );
}

#[test]
fn uris_and_names_are_checked() {
    assert_eq!(path_from_uri("file:///a/../b"), None);
    assert_eq!(path_from_uri("https://x/y"), None);
    assert_eq!(path_from_uri("file://other/x"), None);
    assert_eq!(path_from_uri("file:///a%00b"), None);
    let path = std::path::Path::new("/home/a/ü b#.png");
    assert_eq!(path_from_uri(&uri_from_path(path)).unwrap(), path);
    assert_eq!(safe_name("../../etc/passwd"), "passwd");
    assert_eq!(safe_name(".."), "file");
    assert_eq!(safe_name(""), "file");
}

#[test]
fn every_portal_has_a_backend() {
    assert_eq!(
        backend(FILE_CHOOSER),
        Some("org.freedesktop.impl.portal.desktop.derisk")
    );
    assert_eq!(
        backend(ACCESS),
        Some("org.freedesktop.impl.portal.desktop.derisk")
    );
    assert_eq!(
        backend(SCREENSHOT),
        Some("org.freedesktop.impl.portal.desktop.derisk")
    );
    assert_eq!(backend("org.freedesktop.impl.portal.Settings"), None);
}
