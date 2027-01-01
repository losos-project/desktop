//! Calls over aria2's JSON-RPC interface.

use std::io::{Read, Write};
use std::net::{Ipv4Addr, TcpStream};
use std::time::Duration;

use serde_json::{json, Value};

use super::aria2::Aria2;

impl Aria2 {
    pub(super) fn token(&self) -> String {
        format!("token:{}", self.secret)
    }

    /// Calls `method` with the secret before `params`; aria2's answer, or
    /// its error's message.
    pub(super) fn call(&self, method: &str, params: Vec<Value>) -> Result<Value, String> {
        let mut all = vec![json!(self.token())];
        all.extend(params);
        self.call_bare(method, &Value::Array(all))
    }

    /// Calls `method` with `params` as they are (`system.multicall`
    /// carries the secret in each call it holds).
    pub(super) fn call_bare(&self, method: &str, params: &Value) -> Result<Value, String> {
        let body = json!({"jsonrpc": "2.0", "id": "danube", "method": method, "params": params})
            .to_string();
        let mut stream =
            TcpStream::connect((Ipv4Addr::LOCALHOST, self.port)).map_err(|e| e.to_string())?;
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .map_err(|e| e.to_string())?;
        write!(
            stream,
            "POST /jsonrpc HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        )
        .map_err(|e| e.to_string())?;
        let mut response = Vec::new();
        stream
            .read_to_end(&mut response)
            .map_err(|e| e.to_string())?;
        answer(&response)
    }
}

/// The JSON-RPC answer in an HTTP response: its `result`, or its error's
/// message. aria2 answers errors with status 400 and the same JSON body,
/// so the status line is not read.
fn answer(response: &[u8]) -> Result<Value, String> {
    let text = String::from_utf8_lossy(response);
    let body = text
        .split_once("\r\n\r\n")
        .map(|(_, body)| body)
        .ok_or("aria2 sent no HTTP body")?;
    let json: Value = serde_json::from_str(body).map_err(|e| format!("aria2 sent no JSON: {e}"))?;
    if let Some(error) = json.get("error") {
        return Err(error["message"]
            .as_str()
            .unwrap_or("aria2 refused")
            .to_owned());
    }
    json.get("result")
        .cloned()
        .ok_or_else(|| "aria2 sent no result".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_and_errors() {
        let ok = b"HTTP/1.1 200 OK\r\nContent-Length: 40\r\n\r\n{\"id\":\"danube\",\"jsonrpc\":\"2.0\",\"result\":\"2089b05ecca3d829\"}";
        assert_eq!(answer(ok), Ok(json!("2089b05ecca3d829")));
        let refused = b"HTTP/1.1 400 Bad Request\r\n\r\n{\"id\":1,\"jsonrpc\":\"2.0\",\"error\":{\"code\":1,\"message\":\"Unauthorized\"}}";
        assert_eq!(answer(refused), Err("Unauthorized".into()));
        assert!(answer(b"HTTP/1.1 200 OK\r\n").is_err());
    }
}
