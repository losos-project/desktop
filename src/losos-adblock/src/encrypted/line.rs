//! A server as the settings files name it, one a line.

use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, Mutex};

use rustls::pki_types::ServerName;

use super::{Protocol, Server};

/// Why a server line could not be read.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum LineError {
    #[error("{0} is neither an https:// nor a tls:// URL")]
    Url(String),
    #[error("{0} names no address to reach it at")]
    NoAddress(String),
    #[error("{0} is not an IP address")]
    Address(String),
}

/// A server from a line `https://host[:port]/path ADDRESS...` or
/// `tls://host[:port] ADDRESS...`.
pub fn parse_line(line: &str) -> Result<Server, LineError> {
    let mut words = line.split_whitespace();
    let url = words.next().unwrap_or_default();
    let (rest, https) = if let Some(rest) = url.strip_prefix("https://") {
        (rest, true)
    } else if let Some(rest) = url.strip_prefix("tls://") {
        (rest, false)
    } else {
        return Err(LineError::Url(url.into()));
    };
    let (authority, path) = match rest.find('/') {
        Some(at) => (&rest[..at], &rest[at..]),
        None => (rest, "/dns-query"),
    };
    // A path means nothing to DNS over TLS; one that is not "/" is a URL
    // meant for HTTPS.
    if !https && !matches!(path, "/" | "/dns-query") {
        return Err(LineError::Url(url.into()));
    }
    let (host, port) = match authority.rsplit_once(':') {
        // An IPv6 literal is bracketed; a colon inside it is not a port.
        Some((host, port)) if !port.contains(']') => (
            host,
            port.parse::<u16>()
                .map_err(|_| LineError::Url(url.into()))?,
        ),
        _ => (authority, if https { 443 } else { 853 }),
    };
    let host = host.trim_start_matches('[').trim_end_matches(']');
    let name = ServerName::try_from(host.to_owned()).map_err(|_| LineError::Url(url.into()))?;
    let mut addrs = Vec::new();
    for word in words {
        let ip: IpAddr = word.parse().map_err(|_| LineError::Address(word.into()))?;
        addrs.push(SocketAddr::new(ip, port));
    }
    // A host that is itself an address needs no other.
    if let Ok(ip) = host.parse::<IpAddr>() {
        if addrs.is_empty() {
            addrs.push(SocketAddr::new(ip, port));
        }
    }
    if addrs.is_empty() {
        return Err(LineError::NoAddress(url.into()));
    }
    let protocol = if https {
        Protocol::Https {
            authority: authority.into(),
            path: path.into(),
        }
    } else {
        Protocol::Tls
    };
    Ok(Server {
        url: url.into(),
        host: name,
        protocol,
        addrs,
        idle: Mutex::new(Vec::new()),
        resting: Mutex::new(None),
    })
}

/// The servers in a file of such lines, skipping blank ones and `#`
/// comments; a line that cannot be read is reported and left out.
pub fn parse(text: &str) -> Vec<Arc<Server>> {
    let mut out = Vec::new();
    for line in text.lines() {
        let line = line.split('#').next().unwrap_or_default().trim();
        if line.is_empty() {
            continue;
        }
        match parse_line(line) {
            Ok(server) => out.push(Arc::new(server)),
            Err(error) => tracing::warn!(%error, "encrypted DNS server left out"),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_server_line() {
        let server = parse_line("https://dns.quad9.net/dns-query 9.9.9.9 2620:fe::fe").unwrap();
        assert_eq!(
            server.protocol,
            Protocol::Https {
                authority: "dns.quad9.net".into(),
                path: "/dns-query".into()
            }
        );
        assert_eq!(
            server.addrs,
            vec![
                "9.9.9.9:443".parse::<SocketAddr>().unwrap(),
                "[2620:fe::fe]:443".parse::<SocketAddr>().unwrap()
            ]
        );
    }

    #[test]
    fn a_port_carries_to_every_address() {
        let server = parse_line("https://doh.test:8443/q 10.0.0.1").unwrap();
        assert!(
            matches!(&server.protocol, Protocol::Https { authority, .. } if authority == "doh.test:8443")
        );
        assert_eq!(
            server.addrs,
            vec!["10.0.0.1:8443".parse::<SocketAddr>().unwrap()]
        );
    }

    #[test]
    fn reads_a_tls_line() {
        let server = parse_line("tls://dns.quad9.net 9.9.9.9").unwrap();
        assert_eq!(server.protocol, Protocol::Tls);
        assert_eq!(
            server.addrs,
            vec!["9.9.9.9:853".parse::<SocketAddr>().unwrap()]
        );
        assert!(matches!(
            parse_line("tls://dns.quad9.net/path 9.9.9.9"),
            Err(LineError::Url(_))
        ));
    }

    #[test]
    fn an_address_host_needs_no_other() {
        let server = parse_line("https://9.9.9.9/dns-query").unwrap();
        assert_eq!(
            server.addrs,
            vec!["9.9.9.9:443".parse::<SocketAddr>().unwrap()]
        );
    }

    #[test]
    fn a_name_without_addresses_is_refused() {
        // Looking the resolver up would be a plain query of its own.
        assert_eq!(
            parse_line("https://dns.example/dns-query").unwrap_err(),
            LineError::NoAddress("https://dns.example/dns-query".into())
        );
        assert!(matches!(
            parse_line("http://dns.example 1.1.1.1"),
            Err(LineError::Url(_))
        ));
    }
}
