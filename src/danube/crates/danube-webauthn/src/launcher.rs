//! The socket between the sandboxed browser and the launcher outside it,
//! which asks the keys: both of its ends.

use std::io::{self, BufRead, BufReader, Write};
use std::net::Shutdown;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;

use crossbeam_channel::{select, Receiver};
use serde_json::{json, Value};
use tracing::{debug, warn};

use super::keys::run;
use super::{parse, Refusal, Request, Status, KEYS_ENV};

/// Answers the bridge's `message` from the tab at `uri`, which the engine
/// has checked as `request`: through the launcher when the browser runs in
/// its sandbox, or here when it runs without one (`--no-sandbox`).
pub fn answer(
    message: &str,
    uri: &str,
    request: &Request,
    status: impl Fn(Status),
    pins: &Receiver<String>,
    cancel: &Receiver<()>,
) -> String {
    let Some(socket) = std::env::var_os(KEYS_ENV) else {
        return run(request, status, pins, cancel);
    };
    through(Path::new(&socket), message, uri, status, pins, cancel).unwrap_or_else(|error| {
        warn!(%error, "cannot reach the launcher to ask the security keys");
        Refusal::not_allowed("Danube cannot reach the security keys.").to_json()
    })
}

/// The browser's half of a request the launcher asks the keys for: the
/// request goes as one line, the PIN and Cancel the person gives follow
/// it, and the launcher's lines say how it is going until its answer.
fn through(
    socket: &Path,
    message: &str,
    uri: &str,
    status: impl Fn(Status),
    pins: &Receiver<String>,
    cancel: &Receiver<()>,
) -> io::Result<String> {
    let stream = UnixStream::connect(socket)?;
    let writer = stream.try_clone()?;
    writeln!(&writer, "{}", json!({ "message": message, "uri": uri }))?;
    let (heard, lines) = crossbeam_channel::bounded::<String>(8);
    std::thread::scope(|scope| {
        scope.spawn(move || {
            for line in BufReader::new(stream).lines() {
                let Ok(line) = line else { break };
                if heard.send(line).is_err() {
                    break;
                }
            }
        });
        // A side that has gone is waited on no more.
        let (mut pins, mut cancel) = (pins.clone(), cancel.clone());
        let result = loop {
            select! {
                recv(lines) -> line => {
                    let Ok(line) = line else {
                        break Err(io::Error::new(io::ErrorKind::UnexpectedEof, "the launcher hung up"));
                    };
                    let Ok(said) = serde_json::from_str::<Value>(&line) else { continue };
                    if let Some(answer) = said.get("answer").and_then(Value::as_str) {
                        break Ok(answer.to_owned());
                    }
                    if let Some(now) = Status::from_json(&said) {
                        status(now);
                    }
                }
                recv(pins) -> pin => match pin {
                    Ok(pin) => {
                        let _ = writeln!(&writer, "{}", json!({ "pin": pin }));
                    }
                    Err(_) => pins = crossbeam_channel::never(),
                },
                recv(cancel) -> asked => {
                    let _ = writeln!(&writer, "{}", json!({ "cancel": true }));
                    if asked.is_err() {
                        cancel = crossbeam_channel::never();
                    }
                }
            }
        };
        // Ends the reader, and tells the launcher nobody is listening.
        let _ = writer.shutdown(Shutdown::Both);
        result
    })
}

/// The launcher's half, outside the sandbox: each connection is one
/// request from the browser, asked of the keys on a thread of its own.
/// The request is checked again here, as if the browser had not.
pub fn serve(listener: &UnixListener) {
    for stream in listener.incoming() {
        let Ok(stream) = stream else { continue };
        let spawned = std::thread::Builder::new()
            .name("security-key".into())
            .spawn(move || {
                if let Err(error) = serve_one(stream) {
                    debug!(%error, "a security key request ended early");
                }
            });
        if let Err(error) = spawned {
            warn!(%error, "cannot start asking the security keys");
        }
    }
}

fn serve_one(stream: UnixStream) -> io::Result<()> {
    let out = stream.try_clone()?;
    let mut reader = BufReader::new(stream);
    let mut first = String::new();
    reader.read_line(&mut first)?;
    let asked: Value = serde_json::from_str(&first).map_err(io::Error::other)?;
    let message = asked
        .get("message")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let uri = asked.get("uri").and_then(Value::as_str).unwrap_or_default();
    let request = match parse(message, uri) {
        Ok(request) => request,
        Err(refusal) => {
            writeln!(&out, "{}", json!({ "answer": refusal.to_json() }))?;
            return Ok(());
        }
    };
    let (typed, pins) = crossbeam_channel::bounded(1);
    let (cancelled, cancel) = crossbeam_channel::bounded(1);
    std::thread::scope(|scope| {
        scope.spawn(move || {
            for line in reader.lines() {
                let Ok(line) = line else { break };
                let Ok(said) = serde_json::from_str::<Value>(&line) else {
                    continue;
                };
                if let Some(pin) = said.get("pin").and_then(Value::as_str) {
                    let _ = typed.try_send(pin.to_owned());
                } else if said.get("cancel").is_some() {
                    let _ = cancelled.try_send(());
                }
            }
            // The browser hung up: nobody is left to touch the key for.
            let _ = cancelled.try_send(());
        });
        let answer = run(
            &request,
            |now| {
                let _ = writeln!(&out, "{}", now.to_json());
            },
            &pins,
            &cancel,
        );
        let written = writeln!(&out, "{}", json!({ "answer": answer }));
        // Ends the reader, whose thread the scope waits for.
        let _ = out.shutdown(Shutdown::Both);
        written
    })
}
#[cfg(test)]
mod tests;
