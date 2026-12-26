//! What derisk says on its socket: answers to requests, and menu picks.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::sync::Mutex;
use std::time::Duration;

use app_windows_protocol::{ActivateMenu, Message};
use crossbeam_channel::{Receiver, RecvTimeoutError, Sender};
use serde_json::Value;

use crate::link::Link;

/// Sorts what derisk says into answers to requests and menu picks.
pub(super) fn listen(
    reader: BufReader<UnixStream>,
    answers: &Sender<Value>,
    windows: &Mutex<HashMap<u64, u32>>,
    link: &Link,
) {
    for said in reader.lines() {
        let Ok(said) = said else { return };
        let Ok(value) = serde_json::from_str::<Value>(&said) else {
            continue;
        };
        if value.get("event").and_then(Value::as_str) == Some("menu") {
            let derisk_window = value
                .get("window")
                .and_then(Value::as_u64)
                .unwrap_or_default();
            let item = value
                .get("item")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned();
            if let Some(&window) = windows.lock().unwrap().get(&derisk_window) {
                link.send(Message::ActivateMenu(ActivateMenu { window, item }));
            }
        } else if value.get("event").is_none() && answers.send(value).is_err() {
            return;
        }
    }
}

pub(super) fn request(
    stream: &mut UnixStream,
    answers: &Receiver<Value>,
    request: &Value,
) -> Result<Value, String> {
    // An answer that came after its request gave up would otherwise be
    // taken for this one's.
    while answers.try_recv().is_ok() {}
    writeln!(stream, "{request}").map_err(|e| e.to_string())?;
    // derisk answers from its own loop, which can be busy for seconds while
    // a new window maps on a slow machine.
    match answers.recv_timeout(Duration::from_secs(10)) {
        Ok(answer) if answer["ok"] == true => Ok(answer["result"].clone()),
        Ok(answer) => Err(answer["error"].as_str().unwrap_or("refused").to_owned()),
        Err(RecvTimeoutError::Timeout) => Err("derisk did not answer".into()),
        Err(RecvTimeoutError::Disconnected) => Err("derisk went away".into()),
    }
}
