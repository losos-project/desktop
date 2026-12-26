//! A connection to the relay, from the host or from a machine.

use std::io::{self, Read, Write};
use std::os::unix::net::UnixStream;

use super::Place;
use crate::{HOST_CID, RELAY_PORT, RELAY_SOCKET};

/// A connection to the relay.
pub enum Relay {
    Unix(UnixStream),
    Vsock(vsock::VsockStream),
}

impl Relay {
    /// A new connection from `place`.
    ///
    /// # Errors
    /// If the relay is not listening there.
    pub fn connect(place: Place) -> io::Result<Relay> {
        Ok(match place {
            Place::Host => Relay::Unix(UnixStream::connect(RELAY_SOCKET)?),
            Place::Machine => Relay::Vsock(vsock::VsockStream::connect_with_cid_port(
                HOST_CID, RELAY_PORT,
            )?),
        })
    }

    pub(super) fn try_clone(&self) -> io::Result<Relay> {
        Ok(match self {
            Relay::Unix(s) => Relay::Unix(s.try_clone()?),
            Relay::Vsock(s) => Relay::Vsock(s.try_clone()?),
        })
    }
}

impl Read for Relay {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        match self {
            Relay::Unix(s) => s.read(buf),
            Relay::Vsock(s) => s.read(buf),
        }
    }
}

impl Write for Relay {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        match self {
            Relay::Unix(s) => s.write(buf),
            Relay::Vsock(s) => s.write(buf),
        }
    }
    fn flush(&mut self) -> io::Result<()> {
        match self {
            Relay::Unix(s) => s.flush(),
            Relay::Vsock(s) => s.flush(),
        }
    }
}
