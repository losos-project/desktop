//! How a request is going, as the bar shows it and as it crosses the
//! launcher's socket.

use serde_json::{json, Value};

/// How the request is going, for the bar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Status {
    /// Waiting for a touch. With several keys in, the one touched is used.
    Touch,
    /// The key wants its PIN; `retries` when it said how many are left,
    /// `wrong` after a wrong one.
    Pin { retries: Option<u8>, wrong: bool },
}

impl Status {
    /// As the launcher sends it to the browser.
    pub(super) fn to_json(&self) -> Value {
        match self {
            Status::Touch => json!({ "status": "touch" }),
            Status::Pin { retries, wrong } => {
                json!({ "status": "pin", "retries": retries, "wrong": wrong })
            }
        }
    }

    pub(super) fn from_json(said: &Value) -> Option<Self> {
        match said.get("status")?.as_str()? {
            "touch" => Some(Status::Touch),
            "pin" => Some(Status::Pin {
                retries: said
                    .get("retries")
                    .and_then(Value::as_u64)
                    .and_then(|n| u8::try_from(n).ok()),
                wrong: said.get("wrong").and_then(Value::as_bool) == Some(true),
            }),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn statuses_cross_the_socket() {
        for status in [
            Status::Touch,
            Status::Pin {
                retries: Some(3),
                wrong: true,
            },
            Status::Pin {
                retries: None,
                wrong: false,
            },
        ] {
            assert_eq!(Status::from_json(&status.to_json()), Some(status));
        }
    }
}
