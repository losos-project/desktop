//! One browser per profile: later `danube` runs hand their URLs to the
//! first over a socket in its cache directory.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;
use std::time::Duration;

use tracing::warn;

use crate::{stopped, Stop};
use danube_shared::{Command, Commands, ExtCommand};

/// Hands `uris` to a Danube already running on this profile; `false` when
/// there is none.
pub(super) fn hand_over(socket: &Path, uris: &[String]) -> bool {
    tell_instance(socket, &serde_json::json!(uris))
}

/// Sends `line` to the running Danube's instance socket; `false` when
/// there is none.
pub(super) fn tell_instance(socket: &Path, line: &serde_json::Value) -> bool {
    let Ok(mut stream) = UnixStream::connect(socket) else {
        return false;
    };
    let line = line.to_string() + "\n";
    stream.write_all(line.as_bytes()).is_ok()
}

/// The socket later `danube` runs hand their URLs to.
pub(super) fn listener(socket: &Path) -> Option<UnixListener> {
    if let Some(dir) = socket.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    // A socket left by a browser that crashed; hand_over found nobody on it.
    let _ = std::fs::remove_file(socket);
    let listener = UnixListener::bind(socket)
        .and_then(|listener| listener.set_nonblocking(true).map(|()| listener))
        .inspect_err(|error| warn!(%error, "cannot take URLs from other danube runs"))
        .ok()?;
    Some(listener)
}

/// Takes URLs from later `danube` runs and opens each in a new tab, until
/// told to stop. The socket is non-blocking so that the stop is seen
/// within a poll.
pub(super) fn listen(listener: &UnixListener, commands: &Commands, stop: &Stop) {
    loop {
        match listener.accept() {
            Ok((stream, _)) => {
                let mut line = String::new();
                if BufReader::new(stream).read_line(&mut line).is_err() {
                    continue;
                }
                // A JSON array of URLs, or `{"reload_extensions": id}` from
                // `danube install-extension`.
                let value: serde_json::Value = serde_json::from_str(&line).unwrap_or_default();
                if let Some(id) = value.get("reload_extensions") {
                    commands.send(Command::Extensions(ExtCommand::Reload(
                        id.as_str().map(str::to_owned),
                    )));
                    continue;
                }
                let uris: Vec<String> = serde_json::from_value(value).unwrap_or_default();
                if uris.is_empty() {
                    commands.send(Command::NewTab {
                        uri: None,
                        activate: true,
                    });
                }
                for (n, uri) in uris.into_iter().enumerate() {
                    commands.send(Command::NewTab {
                        uri: Some(uri),
                        activate: n == 0,
                    });
                }
            }
            Err(_) => {
                if stopped(stop, Duration::from_millis(200)) {
                    return;
                }
            }
        }
    }
}
