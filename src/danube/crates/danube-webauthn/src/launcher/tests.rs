use super::*;

#[test]
fn the_launcher_checks_requests_again() {
    let dir = std::env::temp_dir().join(format!("danube-keys-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let socket = dir.join("keys");
    let _ = std::fs::remove_file(&socket);
    let listener = UnixListener::bind(&socket).unwrap();
    std::thread::spawn(move || serve(&listener));
    let (_typed, pins) = crossbeam_channel::bounded(1);
    let (_cancelled, cancel) = crossbeam_channel::bounded(1);
    let message = json!({
        "op": "get",
        "origin": "http://example.com",
        "publicKey": { "challenge": "AQID" },
    })
    .to_string();
    // A page the browser should never have passed on is refused there
    // too, before any key hears of it.
    let answer = through(
        &socket,
        &message,
        "http://example.com/",
        |_| {},
        &pins,
        &cancel,
    );
    assert_eq!(
        answer.unwrap(),
        Refusal::security("Security keys need a page served over HTTPS.").to_json()
    );
    let _ = std::fs::remove_dir_all(dir);
}
