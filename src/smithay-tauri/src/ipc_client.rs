//! Blocking JSON-lines client for the compositor IPC socket.

use crate::ipc::{Command, Request, encode_line};
use miette::{Context, IntoDiagnostic};
use serde_json::Value;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::time::Duration;

const READ_TIMEOUT: Duration = Duration::from_secs(10);

/// A blocking connection to the compositor IPC socket.
pub struct IpcClient {
    reader: BufReader<UnixStream>,
    next_id: u64,
}

impl IpcClient {
    /// Connects to the IPC socket and applies the call read timeout.
    pub fn connect(path: &Path) -> miette::Result<Self> {
        Self::open(path, Some(READ_TIMEOUT))
    }

    /// Sends one command and waits for the reply with the matching id.
    pub fn call(&mut self, command: Command) -> miette::Result<Value> {
        self.request(command)
    }

    /// Opens a dedicated subscription connection and returns its event stream.
    pub fn subscribe(path: &Path) -> miette::Result<impl Iterator<Item = miette::Result<Value>>> {
        let mut client = Self::open(path, None)?;
        client.request(Command::Subscribe)?;
        let IpcClient { reader, .. } = client;
        Ok(EventStream { reader })
    }

    fn open(path: &Path, timeout: Option<Duration>) -> miette::Result<Self> {
        let stream = UnixStream::connect(path)
            .into_diagnostic()
            .wrap_err_with(|| format!("connecting to IPC socket {}", path.display()))?;
        stream
            .set_read_timeout(timeout)
            .into_diagnostic()
            .wrap_err("setting the IPC read timeout")?;
        Ok(Self {
            reader: BufReader::new(stream),
            next_id: 1,
        })
    }

    fn request(&mut self, command: Command) -> miette::Result<Value> {
        let id = self.next_id;
        self.next_id = self.next_id.wrapping_add(1);

        let line = encode_line(&Request { id, command }).into_diagnostic()?;
        let stream = self.reader.get_mut();
        stream.write_all(line.as_bytes()).into_diagnostic()?;
        stream.flush().into_diagnostic()?;

        loop {
            let mut line = String::new();
            let read = self.reader.read_line(&mut line).into_diagnostic()?;
            if read == 0 {
                return Err(miette::miette!(
                    "IPC connection closed before reply to request {id}"
                ));
            }

            let line = line.trim();
            if line.is_empty() {
                continue;
            }

            let value: Value = serde_json::from_str(line)
                .into_diagnostic()
                .wrap_err_with(|| format!("invalid IPC line: {line}"))?;

            if value.get("event").is_some() {
                continue;
            }

            if value.get("id").and_then(Value::as_u64) != Some(id) {
                continue;
            }

            if let Some(message) = value.get("error").and_then(Value::as_str) {
                return Err(miette::miette!("{message}"));
            }

            if let Some(ok) = value.get("ok") {
                return Ok(ok.clone());
            }

            return Err(miette::miette!("malformed IPC reply: {line}"));
        }
    }
}

struct EventStream {
    reader: BufReader<UnixStream>,
}

impl Iterator for EventStream {
    type Item = miette::Result<Value>;

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            let mut line = String::new();
            match self.reader.read_line(&mut line) {
                Ok(0) => return None,
                Ok(_) => {
                    let line = line.trim();
                    if line.is_empty() {
                        continue;
                    }

                    match serde_json::from_str(line) {
                        Ok(value) => return Some(Ok(value)),
                        Err(error) => {
                            return Some(Err(miette::miette!("invalid IPC event line: {error}")));
                        }
                    }
                }
                Err(error) => {
                    return Some(Err(miette::miette!("reading IPC event: {error}")));
                }
            }
        }
    }
}
