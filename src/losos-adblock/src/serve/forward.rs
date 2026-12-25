//! Asking the upstreams in plain DNS, over UDP or TCP as the client did.

use std::io::{self, Read, Write};
use std::net::{SocketAddr, TcpStream, UdpSocket};
use std::time::Duration;

use tracing::debug;

use super::state::Shared;
use crate::upstreams::forced;

/// How long one upstream gets before the next is tried.
const UPSTREAM_TIMEOUT: Duration = Duration::from_secs(2);

/// The first upstream's reply to `query`, if any gives one. Forced servers
/// are read for each query, so one never goes to a server known from before
/// they were.
pub(super) fn forward(shared: &Shared, query: &[u8], tcp: bool) -> Option<Vec<u8>> {
    let upstreams = match forced(&shared.own) {
        Some(servers) => servers,
        None => shared.state.read().ok()?.upstreams.clone(),
    };
    for upstream in upstreams {
        let result = if tcp {
            forward_tcp(upstream, query)
        } else {
            forward_udp(upstream, query)
        };
        match result {
            Ok(reply) => return Some(reply),
            Err(error) => debug!(%upstream, %error, "upstream failed"),
        }
    }
    None
}

fn forward_udp(upstream: SocketAddr, query: &[u8]) -> io::Result<Vec<u8>> {
    let bind: SocketAddr = if upstream.is_ipv4() {
        "0.0.0.0:0".parse().unwrap()
    } else {
        "[::]:0".parse().unwrap()
    };
    let socket = UdpSocket::bind(bind)?;
    socket.connect(upstream)?;
    socket.set_read_timeout(Some(UPSTREAM_TIMEOUT))?;
    socket.send(query)?;
    let mut buf = vec![0u8; 65535];
    loop {
        let n = socket.recv(&mut buf)?;
        // Only the reply to this query: same id. A connected socket already
        // drops packets from anyone else.
        if n >= 2 && buf[..2] == query[..2] {
            buf.truncate(n);
            return Ok(buf);
        }
    }
}

fn forward_tcp(upstream: SocketAddr, query: &[u8]) -> io::Result<Vec<u8>> {
    let mut stream = TcpStream::connect_timeout(&upstream, UPSTREAM_TIMEOUT)?;
    stream.set_read_timeout(Some(UPSTREAM_TIMEOUT))?;
    stream.set_write_timeout(Some(UPSTREAM_TIMEOUT))?;
    stream.write_all(&(query.len() as u16).to_be_bytes())?;
    stream.write_all(query)?;
    read_tcp_message(&mut stream)
}

pub(super) fn read_tcp_message(stream: &mut TcpStream) -> io::Result<Vec<u8>> {
    let mut len = [0u8; 2];
    stream.read_exact(&mut len)?;
    let mut message = vec![0u8; u16::from_be_bytes(len) as usize];
    stream.read_exact(&mut message)?;
    Ok(message)
}
