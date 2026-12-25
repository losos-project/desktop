//! DNS over HTTPS (RFC 8484) and DNS over TLS (RFC 7858) to the
//! forwarder's upstreams, while encrypted DNS is on (docs/adblock.md,
//! "Encrypted DNS").
//!
//! Plain DNS shows every name a machine looks up to whoever carries its
//! traffic, the Wi-Fi's owner and the ISP, and lets them answer instead of
//! the server. Encrypted, they see a TLS connection to a resolver and
//! nothing of what it carries. The two differ in what that connection
//! looks like: DNS over TLS has a port of its own, 853, which a network can
//! block or single out at a glance, while DNS over HTTPS is on 443 among
//! every web page. A server list can mix both, and the forwarder tries
//! them in order.
//!
//! Each server is named by its URL, `https://` or `tls://`, and the
//! addresses to reach it at. The addresses are not looked up: looking up
//! the resolver's own name would be the one plain query left, and an
//! answer from the network would pick which server is trusted. The URL's
//! host is still what the certificate is checked against.
//!
//! Connections stay open between queries: resolved caches and coalesces,
//! so a desktop's cache misses are a few a second at most, and a kept
//! connection saves the TLS handshake on each. Over HTTPS that is
//! HTTP/1.1, one query per POST; nothing here needs HTTP/2's streams. Over
//! TLS it is DNS's own TCP framing, a length and the message.

mod connection;
mod http;
mod line;

use std::io;
use std::net::SocketAddr;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use rustls::pki_types::ServerName;
use tracing::debug;

use connection::Tls;
pub use line::{parse, parse_line};

/// Idle connections kept per server: one per forwarder worker is the most
/// that can be in use at once.
const IDLE: usize = 8;

/// How long a server that failed is asked only after the others: a
/// network that blocks port 853 would otherwise cost every query the
/// connect timeout before the next server is tried.
const REST: Duration = Duration::from_secs(60);

/// How a server is spoken to.
#[derive(Debug, PartialEq, Eq)]
enum Protocol {
    /// DNS over HTTPS: the `Host` header (the URL's host, and its port if
    /// not 443) and the path to POST to.
    Https { authority: String, path: String },
    /// DNS over TLS.
    Tls,
}

/// A DNS over HTTPS or DNS over TLS server.
pub struct Server {
    /// As written, for logs and `status`.
    pub url: String,
    host: ServerName<'static>,
    protocol: Protocol,
    addrs: Vec<SocketAddr>,
    idle: Mutex<Vec<Tls>>,
    /// Until when it is asked last, after it failed.
    resting: Mutex<Option<Instant>>,
}

impl PartialEq for Server {
    fn eq(&self, other: &Self) -> bool {
        self.url == other.url && self.addrs == other.addrs
    }
}

impl std::fmt::Debug for Server {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} at {:?}", self.url, self.addrs)
    }
}

impl Server {
    /// The server's reply to `query`, a DNS message, with the query's own
    /// id put back.
    ///
    /// RFC 8484 asks for id 0 on the wire, so the same question is the same
    /// request whoever asks it; the id the stub picked stays here. Over TLS
    /// one query is in flight per connection, so 0 is as good an id there.
    /// A kept
    /// connection may have been closed by the server while idle, so a
    /// failure on one is tried once more on a new connection.
    pub fn ask(&self, query: &[u8]) -> io::Result<Vec<u8>> {
        let result = self.ask_once(query);
        if let Ok(mut resting) = self.resting.lock() {
            *resting = result.is_err().then(|| Instant::now() + REST);
        }
        result
    }

    /// Whether it failed lately and should be asked after the others.
    pub fn resting(&self) -> bool {
        self.resting
            .lock()
            .ok()
            .and_then(|r| *r)
            .is_some_and(|until| Instant::now() < until)
    }

    fn ask_once(&self, query: &[u8]) -> io::Result<Vec<u8>> {
        if query.len() < 2 {
            return Err(io::Error::other("short query"));
        }
        let mut wire = query.to_vec();
        wire[0] = 0;
        wire[1] = 0;
        let kept = self.idle.lock().ok().and_then(|mut idle| idle.pop());
        let mut reply = match kept {
            Some(mut tls) => match self.exchange(&mut tls, &wire) {
                Ok(reply) => Ok((reply, tls)),
                Err(error) => {
                    debug!(url = %self.url, %error, "kept connection failed; reconnecting");
                    let mut tls = self.connect()?;
                    self.exchange(&mut tls, &wire).map(|reply| (reply, tls))
                }
            },
            None => {
                let mut tls = self.connect()?;
                self.exchange(&mut tls, &wire).map(|reply| (reply, tls))
            }
        }
        .map(|((reply, keep), tls)| {
            if keep {
                if let Ok(mut idle) = self.idle.lock() {
                    if idle.len() < IDLE {
                        idle.push(tls);
                    }
                }
            }
            reply
        })?;
        if reply.len() < 12 {
            return Err(io::Error::other("short reply"));
        }
        reply[0] = query[0];
        reply[1] = query[1];
        Ok(reply)
    }
}
