//! The values a WireGuard file's settings hold.

use std::net::Ipv4Addr;

/// A WireGuard key: 32 bytes in base64, 44 characters ending in `=`.
pub(super) fn key(what: &str, value: &str) -> Result<String, String> {
    let ok = value.len() == 44
        && value.ends_with('=')
        && value[..43]
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'+' || b == b'/');
    if ok {
        Ok(value.to_owned())
    } else {
        Err(format!("{what} is not a WireGuard key"))
    }
}

/// `address/prefix`, IPv4; `None` for an IPv6 one, which is skipped.
pub(super) fn ipv4_net(value: &str) -> Result<Option<(Ipv4Addr, u8)>, String> {
    let (addr, prefix) = value.split_once('/').unwrap_or((value, "32"));
    if addr.contains(':') {
        return Ok(None);
    }
    let addr: Ipv4Addr = addr
        .parse()
        .map_err(|_| format!("not an address: {value}"))?;
    let prefix: u8 = prefix
        .parse()
        .ok()
        .filter(|p| *p <= 32)
        .ok_or_else(|| format!("not a prefix: {value}"))?;
    Ok(Some((addr, prefix)))
}

/// `host:port`, the host a name, an IPv4 address or a bracketed IPv6 one.
pub(super) fn endpoint(value: &str) -> Result<(String, u16), String> {
    let bad = || format!("not an endpoint: {value}");
    let (host, port) = value.rsplit_once(':').ok_or_else(bad)?;
    let host = host.trim_start_matches('[').trim_end_matches(']');
    let port: u16 = port.parse().ok().filter(|p| *p != 0).ok_or_else(bad)?;
    let fine = !host.is_empty()
        && host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b':'));
    if !fine {
        return Err(bad());
    }
    Ok((host.to_owned(), port))
}
