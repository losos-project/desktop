//! The client half of SOCKS5, as Tor and the edge's exit both speak it.

use std::io::{self, Read, Write};
use std::net::SocketAddr;

use crate::invalid;

/// Where a SOCKS5 CONNECT goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    /// A name the proxy resolves: the onion service, for Tor.
    Name(String, u16),
    /// An address: what the connection was meant for, for the edge.
    Addr(SocketAddr),
}

/// The client half of RFC 1928's greeting with RFC 1929's username and
/// password, the only method offered.
///
/// # Errors
/// If the stream fails, a field is over 255 bytes, or the proxy refuses them.
pub fn authenticate(
    stream: &mut (impl Read + Write),
    username: &str,
    password: &str,
) -> io::Result<()> {
    stream.write_all(&[5, 1, 2])?;
    let mut chosen = [0u8; 2];
    stream.read_exact(&mut chosen)?;
    if chosen != [5, 2] {
        return Err(refused(format!(
            "the proxy would not take a password ({chosen:?})"
        )));
    }
    let mut request = Vec::with_capacity(3 + username.len() + password.len());
    request.push(1);
    push_field(&mut request, username.as_bytes())?;
    push_field(&mut request, password.as_bytes())?;
    stream.write_all(&request)?;
    let mut status = [0u8; 2];
    stream.read_exact(&mut status)?;
    if status[1] != 0 {
        return Err(refused("the proxy refused the username and password"));
    }
    Ok(())
}

fn push_field(out: &mut Vec<u8>, field: &[u8]) -> io::Result<()> {
    let len = u8::try_from(field.len()).map_err(|_| invalid("a SOCKS field is over 255 bytes"))?;
    out.push(len);
    out.extend_from_slice(field);
    Ok(())
}

/// RFC 1928's CONNECT. On success the stream carries the connection.
///
/// # Errors
/// If the stream fails, the name is over 255 bytes, or the proxy cannot connect.
pub fn connect(stream: &mut (impl Read + Write), target: &Target) -> io::Result<()> {
    let mut request = vec![5, 1, 0];
    let port = match target {
        Target::Name(name, port) => {
            request.push(3);
            push_field(&mut request, name.as_bytes())?;
            *port
        }
        Target::Addr(SocketAddr::V4(a)) => {
            request.push(1);
            request.extend_from_slice(&a.ip().octets());
            a.port()
        }
        Target::Addr(SocketAddr::V6(a)) => {
            request.push(4);
            request.extend_from_slice(&a.ip().octets());
            a.port()
        }
    };
    request.extend_from_slice(&port.to_be_bytes());
    stream.write_all(&request)?;

    let mut head = [0u8; 4];
    stream.read_exact(&mut head)?;
    if head[0] != 5 {
        return Err(invalid("the proxy does not speak SOCKS5"));
    }
    if head[1] != 0 {
        return Err(refused(format!(
            "the proxy could not connect: {}",
            reply(head[1])
        )));
    }
    // The bound address, which nothing here needs, still has to be read
    // off the stream before the connection's own bytes.
    let rest = match head[3] {
        1 => 4 + 2,
        4 => 16 + 2,
        3 => {
            let mut len = [0u8; 1];
            stream.read_exact(&mut len)?;
            usize::from(len[0]) + 2
        }
        other => {
            return Err(invalid(format!(
                "the proxy answered with address type {other}"
            )));
        }
    };
    let mut bound = vec![0u8; rest];
    stream.read_exact(&mut bound)?;
    Ok(())
}

fn refused(e: impl Into<Box<dyn std::error::Error + Send + Sync>>) -> io::Error {
    io::Error::new(io::ErrorKind::ConnectionRefused, e)
}

/// RFC 1928's reply codes, and Tor's own for onion services
/// (tor's doc/socks-extensions.txt), in words for the log.
#[must_use]
pub fn reply(code: u8) -> &'static str {
    match code {
        1 => "general failure",
        2 => "not allowed by the ruleset",
        3 => "network unreachable",
        4 => "host unreachable",
        5 => "connection refused",
        6 => "TTL expired",
        7 => "command not supported",
        8 => "address type not supported",
        0xf0 => "onion service descriptor not found",
        0xf1 => "onion service descriptor is invalid",
        0xf2 => "onion service introduction failed",
        0xf3 => "onion service rendezvous failed",
        0xf4 => "onion service needs client authorization",
        0xf5 => "onion service client authorization is wrong",
        0xf6 => "onion address is invalid",
        0xf7 => "onion service introduction timed out",
        _ => "unknown error",
    }
}

#[cfg(test)]
mod tests;
