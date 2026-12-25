//! Which box a connection is for, from the first bytes a client sends, and
//! the hosts file that brings the connections.

use std::net::IpAddr;

/// The host an HTTP request is for, from its `Host` header, without a port
/// and in lower case; `None` until `head` holds every header line.
pub fn http_host(head: &[u8]) -> Option<String> {
    let end = head.windows(4).position(|w| w == b"\r\n\r\n")?;
    let head = std::str::from_utf8(&head[..end]).ok()?;
    let value = head.split("\r\n").skip(1).find_map(|line| {
        let (name, value) = line.split_once(':')?;
        name.trim()
            .eq_ignore_ascii_case("host")
            .then(|| value.trim())
    })?;
    let host = match value.rsplit_once(':') {
        Some((host, port)) if port.chars().all(|c| c.is_ascii_digit()) => host,
        _ => value,
    };
    Some(host.trim_end_matches('.').to_ascii_lowercase())
}

/// How many bytes the TLS record that `start` begins holds, header and all,
/// once its header is there: what has to be read before
/// [`tls_server_name`] can look.
pub fn tls_record_len(start: &[u8]) -> Option<usize> {
    (start.len() >= 5).then(|| 5 + usize::from(u16::from_be_bytes([start[3], start[4]])))
}

/// The name a TLS client asked for in its ClientHello's server_name
/// extension, in lower case. `hello` is the first record the client sent.
pub fn tls_server_name(hello: &[u8]) -> Option<String> {
    let take = |data: &mut &[u8], n: usize| -> Option<Vec<u8>> {
        let (head, rest) = (data.get(..n)?, data.get(n..)?);
        *data = rest;
        Some(head.to_vec())
    };
    let len = |data: &mut &[u8], n: usize| -> Option<usize> {
        Some(
            take(data, n)?
                .iter()
                .fold(0, |sum, b| sum << 8 | usize::from(*b)),
        )
    };
    let mut data = hello;
    // A handshake record, holding a ClientHello.
    if take(&mut data, 5)?.first() != Some(&0x16) || take(&mut data, 1)? != [1] {
        return None;
    }
    let n = len(&mut data, 3)?;
    let mut data = data.get(..n)?;
    // Version and random, then the session, cipher suites and compression.
    take(&mut data, 34)?;
    for width in [1, 2, 1] {
        let n = len(&mut data, width)?;
        take(&mut data, n)?;
    }
    let n = len(&mut data, 2)?;
    let mut extensions = data.get(..n)?;
    while !extensions.is_empty() {
        let kind = len(&mut extensions, 2)?;
        let size = len(&mut extensions, 2)?;
        let body = take(&mut extensions, size)?;
        if kind != 0 {
            continue;
        }
        let mut names = body.get(2..)?;
        while !names.is_empty() {
            let name_type = len(&mut names, 1)?;
            let n = len(&mut names, 2)?;
            let name = take(&mut names, n)?;
            if name_type == 0 {
                let name = String::from_utf8(name).ok()?;
                return Some(name.trim_end_matches('.').to_ascii_lowercase());
            }
        }
    }
    None
}

/// A hosts file for libvirt's dnsmasq: each of `names` at `address`.
pub fn hosts_file<'a>(address: IpAddr, names: impl IntoIterator<Item = &'a str>) -> String {
    names
        .into_iter()
        .map(|name| format!("{address} {name}\n"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_host_a_request_is_for() {
        let request = b"GET / HTTP/1.1\r\nUser-Agent: x\r\nHOST: MattBox.local:80\r\n\r\nbody";
        assert_eq!(http_host(request).as_deref(), Some("mattbox.local"));
        assert_eq!(
            http_host(b"GET / HTTP/1.1\r\nHost: mattbox.local\r\n"),
            None
        );
        assert_eq!(http_host(b"GET / HTTP/1.1\r\nAccept: */*\r\n\r\n"), None);
    }

    #[test]
    fn reads_the_name_a_tls_client_asks_for() {
        // A ClientHello for mattbox.local, as rustls sends one, cut to the
        // fields the parser walks: one cipher suite, no session, and the
        // server_name extension after another one.
        let name = b"MattBox.local";
        let mut sni = vec![0, 0];
        let list_len = (3 + name.len()) as u16;
        let mut list = list_len.to_be_bytes().to_vec();
        list.push(0);
        list.extend((name.len() as u16).to_be_bytes());
        list.extend(name);
        sni.extend((list.len() as u16).to_be_bytes());
        sni.extend(&list);
        let mut extensions = vec![0, 23, 0, 0];
        extensions.extend(sni);
        let mut body = vec![3, 3];
        body.extend([7; 32]);
        body.extend([0, 0, 2, 0x13, 1, 1, 0]);
        body.extend((extensions.len() as u16).to_be_bytes());
        body.extend(extensions);
        let mut handshake = vec![1, 0];
        handshake.extend((body.len() as u16).to_be_bytes());
        handshake.extend(body);
        let mut record = vec![0x16, 3, 1];
        record.extend((handshake.len() as u16).to_be_bytes());
        record.extend(handshake);
        assert_eq!(tls_record_len(&record), Some(record.len()));
        assert_eq!(tls_server_name(&record).as_deref(), Some("mattbox.local"));
        assert_eq!(tls_server_name(&record[..record.len() - 3]), None);
        assert_eq!(tls_server_name(b"GET / HTTP/1.1\r\n\r\n"), None);
    }

    #[test]
    fn writes_a_hosts_file() {
        let at = "192.168.122.40".parse().unwrap();
        assert_eq!(
            hosts_file(at, ["mattbox.local", "oldbox.local"]),
            "192.168.122.40 mattbox.local\n192.168.122.40 oldbox.local\n"
        );
    }
}
