//! One TLS connection to a server: opening it, and a query on it.

use std::io::{self, BufReader, Read, Write};
use std::net::TcpStream;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use rustls::{ClientConfig, ClientConnection, StreamOwned};
use rustls_platform_verifier::BuilderVerifierExt;

use super::http::read_response;
use super::{Protocol, Server};

/// How long a server gets to accept a connection, and then to answer.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(2);
const READ_TIMEOUT: Duration = Duration::from_secs(3);

pub(super) type Tls = StreamOwned<ClientConnection, TcpStream>;

/// The TLS settings every connection of one protocol shares: the system's
/// CA store, as for fetching lists, and the protocol offered by ALPN,
/// HTTP/1.1 as a browser would or RFC 7858's "dot".
fn config(https: bool) -> io::Result<Arc<ClientConfig>> {
    type Cached = OnceLock<Result<Arc<ClientConfig>, String>>;
    static HTTPS: Cached = OnceLock::new();
    static TLS: Cached = OnceLock::new();
    let (cell, alpn): (&Cached, &[u8]) = if https {
        (&HTTPS, b"http/1.1")
    } else {
        (&TLS, b"dot")
    };
    cell.get_or_init(|| {
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        let mut config = ClientConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .and_then(|b| b.with_platform_verifier())
            .map_err(|e| e.to_string())?
            .with_no_client_auth();
        config.alpn_protocols = vec![alpn.to_vec()];
        Ok(Arc::new(config))
    })
    .clone()
    .map_err(io::Error::other)
}

impl Server {
    pub(super) fn connect(&self) -> io::Result<Tls> {
        let mut last = io::Error::other("no address");
        for addr in &self.addrs {
            match TcpStream::connect_timeout(addr, CONNECT_TIMEOUT) {
                Ok(tcp) => {
                    tcp.set_read_timeout(Some(READ_TIMEOUT))?;
                    tcp.set_write_timeout(Some(READ_TIMEOUT))?;
                    tcp.set_nodelay(true)?;
                    let https = matches!(self.protocol, Protocol::Https { .. });
                    let conn = ClientConnection::new(config(https)?, self.host.clone())
                        .map_err(io::Error::other)?;
                    return Ok(StreamOwned::new(conn, tcp));
                }
                Err(error) => last = error,
            }
        }
        Err(last)
    }

    /// One query and its reply on `tls`: the reply, and whether the server
    /// lets the connection be used again.
    pub(super) fn exchange(&self, tls: &mut Tls, wire: &[u8]) -> io::Result<(Vec<u8>, bool)> {
        let Protocol::Https { authority, path } = &self.protocol else {
            // DNS's TCP framing: a two-byte length, then the message, each
            // way, in one write so it goes out in one TLS record.
            let mut message = (wire.len() as u16).to_be_bytes().to_vec();
            message.extend_from_slice(wire);
            tls.write_all(&message)?;
            tls.flush()?;
            let mut len = [0u8; 2];
            tls.read_exact(&mut len)?;
            let mut reply = vec![0u8; u16::from_be_bytes(len) as usize];
            tls.read_exact(&mut reply)?;
            return Ok((reply, true));
        };
        let head = format!(
            "POST {path} HTTP/1.1\r\nHost: {authority}\r\nAccept: application/dns-message\r\nContent-Type: application/dns-message\r\nContent-Length: {}\r\n\r\n",
            wire.len()
        );
        let mut request = head.into_bytes();
        request.extend_from_slice(wire);
        tls.write_all(&request)?;
        tls.flush()?;
        read_response(&mut BufReader::new(tls))
    }
}
