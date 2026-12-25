//! Takes a connection the schizo gateway caught and carries it out through
//! the person's LosOS edge, over Tor (docs/schizo-mode.md, "Through an
//! edge").
//!
//! The gateway's firewall redirects every TCP connection from the inside
//! network here while the host has chosen an edge. Each one becomes two
//! SOCKS5 handshakes on one stream: the first asks the gateway's own Tor to
//! reach the edge's onion service, the second asks the edge's exit, at the
//! other end of that circuit, for the address the connection was meant for.
//! The traffic then leaves from the edge, never from a Tor exit, and the
//! edge sees only that it came over Tor.
//!
//! Everything here is the wire and the edge file; `main.rs` is the
//! listener.

mod destination;
mod edge;
mod socks;

use std::io;
use std::net::{IpAddr, Shutdown, SocketAddr, TcpStream};
use std::time::Duration;

pub use destination::{may_leave, original_dst};
pub use edge::{is_onion, Edge};
pub use socks::{authenticate, connect, reply, Target};

/// Where the host's choice reaches the gateway. The host writes
/// /run/losos-schizo/edge/edge.json and shares that folder read-only, which
/// the gateway mounts here.
pub const EDGE_FILE: &str = "/run/losos-edge/edge.json";

/// How long Tor gets to build a circuit to the onion service and the edge
/// to answer for the address. A fresh onion circuit can take half a minute.
pub const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(90);

fn invalid(e: impl Into<Box<dyn std::error::Error + Send + Sync>>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, e)
}

/// Opens the way out for one connection: Tor to the edge's onion, then the
/// edge's exit to `dst`.
///
/// # Errors
/// If Tor or the edge's exit cannot be reached, or refuses.
pub fn open(
    tor: SocketAddr,
    edge: &Edge,
    client: IpAddr,
    dst: SocketAddr,
) -> io::Result<TcpStream> {
    let mut stream = TcpStream::connect_timeout(&tor, HANDSHAKE_TIMEOUT)?;
    stream.set_read_timeout(Some(HANDSHAKE_TIMEOUT))?;
    stream.set_write_timeout(Some(HANDSHAKE_TIMEOUT))?;
    // With `IsolateSOCKSAuth`, Tor's default, a username and password of its
    // own keeps each app on each machine to circuits of its own, as Tor's
    // `TransPort` would have, so two machines never share one to the edge.
    authenticate(&mut stream, &client.to_string(), &dst.port().to_string())?;
    connect(&mut stream, &Target::Name(edge.onion.clone(), edge.port))?;
    authenticate(&mut stream, &edge.username, &edge.password)?;
    connect(&mut stream, &Target::Addr(dst))?;
    stream.set_read_timeout(None)?;
    stream.set_write_timeout(None)?;
    stream.set_nodelay(true)?;
    Ok(stream)
}

/// Copies both ways until both sides have finished, passing each side's
/// end of stream on to the other.
pub fn splice(a: &TcpStream, b: &TcpStream) {
    std::thread::scope(|s| {
        s.spawn(|| pass(a, b));
        pass(b, a);
    });
}

fn pass(from: &TcpStream, to: &TcpStream) {
    let _ = io::copy(&mut &*from, &mut &*to);
    let _ = to.shutdown(Shutdown::Write);
}
