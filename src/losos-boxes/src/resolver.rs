//! A connection to systemd-resolved's Varlink socket.

use std::io::{BufRead, BufReader, Write};
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::time::Duration;

use losos_boxes::{frame, parse_reply, RELAY_PORT, RESOLVE_SOCKET};
use miette::{bail, miette, IntoDiagnostic, Result, WrapErr};
use serde_json::Value;

/// A connection to resolved's Varlink socket.
pub(super) struct Varlink {
    reader: BufReader<UnixStream>,
}

/// Which resolved to ask.
enum Resolved {
    /// This machine's own.
    Here,
    /// The host's, through its relay (relay.rs).
    Host,
}

impl Resolved {
    /// The host's if `LOSOS_BOXES_RESOLVE` is `host`, as the LosOS boxes
    /// machine sets it.
    fn chosen() -> Resolved {
        match std::env::var_os("LOSOS_BOXES_RESOLVE") {
            Some(which) if which == "host" => Resolved::Host,
            _ => Resolved::Here,
        }
    }

    fn connect(&self) -> Result<UnixStream> {
        match self {
            Resolved::Here => UnixStream::connect(RESOLVE_SOCKET)
                .into_diagnostic()
                .wrap_err_with(|| format!("cannot reach systemd-resolved at {RESOLVE_SOCKET}")),
            // Reading, writing and shutting down are the same calls on
            // either kind of socket, so one stream type does for both.
            Resolved::Host => {
                vsock::VsockStream::connect_with_cid_port(vsock::VMADDR_CID_HOST, RELAY_PORT)
                    .map(|stream| UnixStream::from(OwnedFd::from(stream)))
                    .into_diagnostic()
                    .wrap_err_with(|| {
                        format!("cannot reach the host's relay on vsock port {RELAY_PORT}")
                    })
            }
        }
    }
}

impl Varlink {
    pub(super) fn connect() -> Result<Varlink> {
        Ok(Varlink {
            reader: BufReader::new(Resolved::chosen().connect()?),
        })
    }

    /// The same, for calls: resolved gives up on a name after two minutes, and
    /// one that is there is answered in milliseconds.
    pub(super) fn connect_to_call() -> Result<Varlink> {
        let varlink = Varlink::connect()?;
        let stream = varlink.reader.get_ref();
        stream
            .set_read_timeout(Some(Duration::from_secs(20)))
            .into_diagnostic()?;
        Ok(varlink)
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
            None => {
                bail!("systemd-resolved hung up during {method}");
            }
        }
    }
}
