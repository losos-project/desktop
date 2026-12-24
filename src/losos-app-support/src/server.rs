//! Whether a guest's app server answers.

use std::{
    net::{Ipv4Addr, SocketAddr, TcpStream},
    time::Duration,
};

use app_windows_protocol::secure::Keys;

use crate::{guest::Guest, places::Places};

/// A guest's app server, on its port here.
pub struct Server(pub Guest);

impl Server {
    /// How long a guest that is up takes to answer, at most.
    const PATIENCE: Duration = Duration::from_millis(1500);

    /// Whether the server is up and holds this person's token. Podman takes
    /// connections to the port from the moment the container starts, so an
    /// open port says nothing; the handshake does.
    pub fn answers(&self) -> bool {
        self.handshake().is_some()
    }

    fn handshake(&self) -> Option<Keys> {
        let token = Places::of(self.0).token()?;
        let address = SocketAddr::from((Ipv4Addr::LOCALHOST, self.0.port()));
        let mut stream = TcpStream::connect_timeout(&address, Self::PATIENCE).ok()?;
        stream.set_read_timeout(Some(Self::PATIENCE)).ok()?;
        stream.set_write_timeout(Some(Self::PATIENCE)).ok()?;
        Keys::call(&mut stream, token.trim()).ok()
    }
}
