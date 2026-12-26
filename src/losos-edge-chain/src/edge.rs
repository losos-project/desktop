//! The edge the host chose, read from the file it shares with the gateway.

use std::io;
use std::path::Path;

use serde::Deserialize;

use crate::invalid;

/// The edge the host chose, as the network machine enrolled it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Edge {
    /// The edge's v3 onion address, `<56 characters>.onion`.
    pub onion: String,
    /// The port its SOCKS5 exit answers on, on that address.
    pub port: u16,
    /// What the edge gave this computer at enrolment, which its exit asks
    /// for on every connection.
    pub username: String,
    pub password: String,
}

impl Edge {
    /// Reads the edge file.
    ///
    /// # Errors
    /// If the file is gone or wrong. The caller then refuses the connection:
    /// sending it anywhere else is what the person turned the edge on to prevent.
    pub fn read(path: &Path) -> io::Result<Self> {
        let text = std::fs::read_to_string(path)?;
        Self::parse(&text)
    }

    /// The edge that the file's `text` describes.
    ///
    /// # Errors
    /// If it is not such JSON, or its onion, port, username or password cannot be right.
    pub fn parse(text: &str) -> io::Result<Self> {
        let edge: Edge = serde_json::from_str(text).map_err(invalid)?;
        if !is_onion(&edge.onion) {
            return Err(invalid(format!(
                "{:?} is not a v3 onion address",
                edge.onion
            )));
        }
        if edge.port == 0 {
            return Err(invalid("the exit's port is 0"));
        }
        // RFC 1929 gives each field one length byte, and an empty one is
        // the same as none.
        for (name, field) in [("username", &edge.username), ("password", &edge.password)] {
            if field.is_empty() || field.len() > 255 {
                return Err(invalid(format!(
                    "the {name} is empty or longer than 255 bytes"
                )));
            }
        }
        Ok(edge)
    }
}

/// A v3 onion address: 56 base32 characters and `.onion`. Tor checks the
/// key and checksum itself; this only keeps a mistyped file from reaching
/// Tor as a name it would try to resolve.
#[must_use]
pub fn is_onion(host: &str) -> bool {
    host.strip_suffix(".onion").is_some_and(|label| {
        label.len() == 56
            && label
                .bytes()
                .all(|b| b.is_ascii_lowercase() || (b'2'..=b'7').contains(&b))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const ONION: &str = "abcdefghijklmnopqrstuvwxyz234567abcdefghijklmnopqrstuvwx.onion";

    #[test]
    fn reads_the_edge_the_host_wrote() {
        let edge = Edge::parse(&format!(
            r#"{{"onion":"{ONION}","port":1080,"username":"desk-1","password":"s3cret"}}"#
        ))
        .unwrap();
        assert_eq!(edge.port, 1080);
        assert_eq!(edge.username, "desk-1");
    }

    #[test]
    fn refuses_an_edge_file_that_is_not_one() {
        for text in [
            "",
            "{}",
            r#"{"onion":"example.com","port":1080,"username":"a","password":"b"}"#,
            &format!(r#"{{"onion":"{ONION}","port":0,"username":"a","password":"b"}}"#),
            &format!(r#"{{"onion":"{ONION}","port":1080,"username":"","password":"b"}}"#),
            &format!(
                r#"{{"onion":"{ONION}","port":1080,"username":"a","password":"b","via":"x"}}"#
            ),
        ] {
            assert!(Edge::parse(text).is_err(), "{text}");
        }
    }

    #[test]
    fn knows_a_v3_onion_address() {
        assert!(is_onion(ONION));
        assert!(!is_onion(
            "ABCDEFGHIJKLMNOPQRSTUVWXYZ234567ABCDEFGHIJKLMNOPQRSTUVWX.onion"
        ));
        assert!(!is_onion("abcdefghijklmnop.onion"));
        assert!(!is_onion(ONION.trim_end_matches(".onion")));
    }
}
