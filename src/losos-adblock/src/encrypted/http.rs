//! Reading an HTTP/1.1 response, within bounds.

use std::io::{self, BufRead, Read};

/// The largest DNS message, and so the largest body worth reading.
const MAX_BODY: usize = 65535;

/// One line of at most 8 KiB, with its newline, into `line`; a resolver
/// that sends more without ending it is not listened to.
fn bounded_line(reader: &mut impl BufRead, line: &mut String) -> io::Result<usize> {
    let read = reader.take(8192).read_line(line)?;
    if read == 8192 && !line.ends_with('\n') {
        return Err(io::Error::other("a line of the response is too long"));
    }
    Ok(read)
}

/// An HTTP/1.1 response's body, read from `reader`, and whether its
/// connection may carry another request.
pub fn read_response(reader: &mut impl BufRead) -> io::Result<(Vec<u8>, bool)> {
    let mut line = String::new();
    bounded_line(reader, &mut line)?;
    let status = line
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse::<u16>().ok())
        .ok_or_else(|| io::Error::other(format!("not an HTTP response: {line:?}")))?;
    let mut length: Option<usize> = None;
    let mut chunked = false;
    let mut keep = true;
    let mut dns = false;
    let mut ended = false;
    for _ in 0..200 {
        line.clear();
        if bounded_line(reader, &mut line)? == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        let header = line.trim_end();
        if header.is_empty() {
            ended = true;
            break;
        }
        let Some((name, value)) = header.split_once(':') else {
            continue;
        };
        let value = value.trim().to_ascii_lowercase();
        match name.trim().to_ascii_lowercase().as_str() {
            "content-length" => length = value.parse().ok(),
            "transfer-encoding" => chunked = value.contains("chunked"),
            "connection" => keep = !value.contains("close"),
            "content-type" => dns = value.starts_with("application/dns-message"),
            _ => {}
        }
    }
    if !ended {
        return Err(io::Error::other("too many headers"));
    }
    let body = if chunked {
        read_chunked(reader)?
    } else {
        let length = length.ok_or_else(|| io::Error::other("no Content-Length"))?;
        if length > MAX_BODY {
            return Err(io::Error::other("body too large"));
        }
        let mut body = vec![0u8; length];
        reader.read_exact(&mut body)?;
        body
    };
    // The body has been read whatever the status, so the connection is
    // still in step, but only a DNS message is an answer.
    if status != 200 || !dns {
        return Err(io::Error::other(format!("HTTP {status}")));
    }
    Ok((body, keep))
}

fn read_chunked(reader: &mut impl BufRead) -> io::Result<Vec<u8>> {
    let mut body = Vec::new();
    let mut line = String::new();
    loop {
        line.clear();
        bounded_line(reader, &mut line)?;
        let size = usize::from_str_radix(line.trim().split(';').next().unwrap_or("").trim(), 16)
            .map_err(|_| io::Error::other("bad chunk size"))?;
        if size == 0 {
            // Trailers, up to the blank line that ends them: a few.
            for _ in 0..100 {
                line.clear();
                if bounded_line(reader, &mut line)? == 0 || line.trim_end().is_empty() {
                    return Ok(body);
                }
            }
            return Err(io::Error::other("too many trailers"));
        }
        if size > MAX_BODY - body.len() {
            return Err(io::Error::other("body too large"));
        }
        let start = body.len();
        body.resize(start + size, 0);
        reader.read_exact(&mut body[start..])?;
        line.clear();
        bounded_line(reader, &mut line)?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_length_response() {
        let text = b"HTTP/1.1 200 OK\r\nContent-Type: application/dns-message\r\nContent-Length: 3\r\n\r\nabcHTTP/1.1";
        let (body, keep) = read_response(&mut &text[..]).unwrap();
        assert_eq!(body, b"abc");
        assert!(keep);
    }

    #[test]
    fn reads_a_chunked_response() {
        let text = b"HTTP/1.1 200 OK\r\ncontent-type: application/dns-message\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n2\r\nab\r\n1\r\nc\r\n0\r\n\r\n";
        let (body, keep) = read_response(&mut &text[..]).unwrap();
        assert_eq!(body, b"abc");
        assert!(!keep);
    }

    #[test]
    fn an_error_status_is_no_answer() {
        let text =
            b"HTTP/1.1 400 Bad Request\r\nContent-Type: text/plain\r\nContent-Length: 2\r\n\r\nno";
        assert!(read_response(&mut &text[..]).is_err());
    }
}
