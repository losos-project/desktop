//! Varlink's framing: one JSON message, ended by a NUL.

use serde_json::{json, Value};

/// One Varlink call: its JSON and the NUL that ends a message.
#[must_use]
pub fn frame(method: &str, parameters: &Value, more: bool) -> Vec<u8> {
    let mut call = json!({ "method": method, "parameters": parameters });
    if more {
        call["more"] = Value::Bool(true);
    }
    let mut bytes = call.to_string().into_bytes();
    bytes.push(0);
    bytes
}

/// One Varlink reply: its parameters, and whether more replies follow.
#[derive(Debug, PartialEq)]
pub struct Reply {
    pub parameters: Value,
    pub continues: bool,
}

/// Parses one message, without its NUL. A Varlink error becomes `Err` with
/// its name and parameters, so the caller can say what resolved refused.
///
/// # Errors
///
/// When the message is a Varlink error, or not JSON.
pub fn parse_reply(message: &[u8]) -> Result<Reply, String> {
    let value: Value =
        serde_json::from_slice(message).map_err(|e| format!("not a Varlink reply: {e}"))?;
    let parameters = value.get("parameters").cloned().unwrap_or(Value::Null);
    if let Some(error) = value.get("error").and_then(Value::as_str) {
        return Err(if parameters.is_null() {
            error.to_owned()
        } else {
            format!("{error} {parameters}")
        });
    }
    Ok(Reply {
        continues: value.get("continues").and_then(Value::as_bool) == Some(true),
        parameters,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BOX_TYPE, DOMAIN};

    #[test]
    fn frames_a_call_with_more() {
        let bytes = frame(
            "io.systemd.Resolve.BrowseServices",
            &json!({"type": BOX_TYPE, "domain": DOMAIN}),
            true,
        );
        assert_eq!(bytes.last(), Some(&0));
        let call: Value = serde_json::from_slice(&bytes[..bytes.len() - 1]).unwrap();
        assert_eq!(call["method"], "io.systemd.Resolve.BrowseServices");
        assert_eq!(call["parameters"]["type"], "_losos._tcp");
        assert_eq!(call["more"], true);
        let once = frame("io.systemd.Resolve.ResolveService", &json!({}), false);
        let call: Value = serde_json::from_slice(&once[..once.len() - 1]).unwrap();
        assert!(call.get("more").is_none());
    }

    #[test]
    fn reads_replies_and_errors() {
        let reply = parse_reply(br#"{"parameters":{"a":1},"continues":true}"#).unwrap();
        assert!(reply.continues);
        assert_eq!(reply.parameters["a"], 1);
        let error = parse_reply(br#"{"error":"io.systemd.Resolve.NoSuchResourceRecord"}"#);
        assert_eq!(
            error,
            Err("io.systemd.Resolve.NoSuchResourceRecord".to_owned())
        );
        assert!(parse_reply(b"not json").is_err());
    }
}
