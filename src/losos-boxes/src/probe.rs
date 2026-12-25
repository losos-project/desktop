//! Asking a workstation whether it is a box, over HTTP.

use serde_json::Value;

/// Whether `body` is a box's `/setup/state.json`. Every box writes
/// `hostName`, `fqdn` and `tls` into it (setup.nix in the LosOS repository),
/// which together do not turn up by accident.
pub fn is_box_state(body: &[u8]) -> bool {
    let Ok(state) = serde_json::from_slice::<Value>(body) else {
        return false;
    };
    state.get("hostName").is_some_and(Value::is_string)
        && state.get("fqdn").is_some_and(Value::is_string)
        && state.get("tls").is_some_and(Value::is_boolean)
}

/// The request that asks a workstation for a box's state, over HTTP/1.0 so
/// the answer comes whole, without chunks, and the connection closes after.
#[must_use]
pub fn state_request(host: &str) -> String {
    format!("GET /setup/state.json HTTP/1.0\r\nHost: {host}\r\nAccept: application/json\r\n\r\n")
}

/// The body of an HTTP response if its status is 200.
#[must_use]
pub fn ok_body(response: &[u8]) -> Option<&[u8]> {
    let end = response.windows(4).position(|w| w == b"\r\n\r\n")?;
    let status = response[..end].split(|&b| b == b'\r').next()?;
    let mut words = status.split(|&b| b == b' ');
    words.next()?.starts_with(b"HTTP/").then_some(())?;
    (words.next()? == b"200").then_some(&response[end + 4..])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_a_box_by_its_state() {
        let state = br#"{"hostName":"mattbox","fqdn":"mattbox.local","address":"","tls":true,
            "certificate":{"fingerprint":"sha256:00"}}"#;
        assert!(is_box_state(state));
        // Something else's JSON, or a page that is not JSON at all.
        assert!(!is_box_state(br#"{"hostName":"x"}"#));
        assert!(!is_box_state(b"<html>"));
    }

    #[test]
    fn reads_an_http_answer() {
        assert!(state_request("mattbox.local").starts_with("GET /setup/state.json HTTP/1.0\r\n"));
        assert!(state_request("mattbox.local").ends_with("\r\n\r\n"));
        let ok = b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\n\r\n{\"a\":1}";
        assert_eq!(ok_body(ok), Some(&b"{\"a\":1}"[..]));
        assert_eq!(ok_body(b"HTTP/1.1 404 Not Found\r\n\r\nnope"), None);
        assert_eq!(ok_body(b"HTTP/1.1 200 OK\r\n"), None);
        assert_eq!(ok_body(b"SSH-2.0-OpenSSH\r\n\r\n"), None);
    }
}
