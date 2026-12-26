//! A connection to systemd-resolved's Varlink socket.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;

use losos_boxes::{frame, parse_reply, RESOLVE_SOCKET};
use miette::{bail, miette, IntoDiagnostic, Result, WrapErr};
use serde_json::Value;

/// A connection to resolved's Varlink socket.
pub(super) struct Varlink {
    reader: BufReader<UnixStream>,
}

/// The socket resolved answers on: its own, or the one `LOSOS_BOXES_RESOLVE`
/// names, which in the LosOS boxes machine reaches the host's.
fn resolve_socket() -> PathBuf {
    std::env::var_os("LOSOS_BOXES_RESOLVE")
        .filter(|s| !s.is_empty())
        .map_or_else(|| PathBuf::from(RESOLVE_SOCKET), PathBuf::from)
}

impl Varlink {
    pub(super) fn connect() -> Result<Varlink> {
        let socket = resolve_socket();
        let stream = UnixStream::connect(&socket)
            .into_diagnostic()
            .wrap_err_with(|| format!("cannot reach systemd-resolved at {}", socket.display()))?;
        Ok(Varlink {
            reader: BufReader::new(stream),
        })
    }

    /// The stream under the reader, for shutting it down from another thread.
    pub(super) fn handle(&self) -> Result<UnixStream> {
        self.reader.get_ref().try_clone().into_diagnostic()
    }

    pub(super) fn send(&mut self, method: &str, parameters: &Value, more: bool) -> Result<()> {
        self.reader
            .get_mut()
            .write_all(&frame(method, parameters, more))
            .into_diagnostic()
    }

    /// The next reply, or `None` when resolved hung up.
    pub(super) fn receive(&mut self) -> Result<Option<losos_boxes::Reply>> {
        let mut message = Vec::new();
        let read = self.reader.read_until(0, &mut message).into_diagnostic()?;
        if read == 0 || message.last() != Some(&0) {
            return Ok(None);
        }
        message.pop();
        parse_reply(&message).map(Some).map_err(|e| miette!("{e}"))
    }

    /// One call and its one reply.
    pub(super) fn call(&mut self, method: &str, parameters: &Value) -> Result<Value> {
        self.send(method, parameters, false)?;
        match self.receive()? {
            Some(reply) => Ok(reply.parameters),
            None => bail!("systemd-resolved hung up during {method}"),
        }
    }
}
