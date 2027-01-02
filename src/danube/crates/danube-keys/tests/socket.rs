//! Started as `danube-keys.socket` starts it. No key is asked: the request
//! is one that no key may hear of.

use std::io::{BufRead, BufReader, Write};
use std::os::fd::OwnedFd;
use std::os::unix::net::{UnixListener, UnixStream};
use std::process::{Command, Stdio};

use serde_json::{json, Value};

#[test]
fn a_site_cannot_ask_in_another_ones_name() {
    let path = std::env::temp_dir().join(format!("danube-keys-{}", std::process::id()));
    let listener = UnixListener::bind(&path).unwrap();
    // The shell's PID is the program's, which LISTEN_PID has to name.
    let mut keys = Command::new("/bin/sh")
        .arg("-c")
        .arg("LISTEN_PID=$$ LISTEN_FDS=1 exec \"$0\" 3<&0 0</dev/null")
        .arg(env!("CARGO_BIN_EXE_danube-keys"))
        .stdin(OwnedFd::from(listener))
        .spawn()
        .unwrap();

    let stream = UnixStream::connect(&path).unwrap();
    let message = json!({
        "op": "get",
        "origin": "https://other.example",
        "publicKey": { "challenge": "AAAA", "rpId": "bank.example" }
    });
    let asked = json!({ "message": message.to_string(), "uri": "https://other.example/" });
    writeln!(&stream, "{asked}").unwrap();
    let mut line = String::new();
    BufReader::new(&stream).read_line(&mut line).unwrap();
    keys.kill().unwrap();
    keys.wait().unwrap();
    std::fs::remove_file(&path).unwrap();

    let said: Value = serde_json::from_str(&line).unwrap();
    let answer: Value = serde_json::from_str(said["answer"].as_str().unwrap()).unwrap();
    assert_eq!(answer["error"]["name"], "SecurityError", "{answer}");
}

#[test]
fn without_a_socket_it_says_who_starts_it() {
    let output = Command::new(env!("CARGO_BIN_EXE_danube-keys"))
        .stderr(Stdio::piped())
        .output()
        .unwrap();
    assert!(!output.status.success());
    let said = String::from_utf8(output.stderr).unwrap();
    assert!(said.contains("danube-keys.socket"), "{said}");
}
