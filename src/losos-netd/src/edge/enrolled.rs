//! What an edge answers when this machine enrols at it.

use serde::{Deserialize, Serialize};

/// The edge's answer to `POST /exit` (LosOS's edge/registrar/src/exit.rs).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Enrolled {
    /// This machine's address on the edge's interface, `x.x.x.x/32`.
    pub address: String,
    pub server_public_key: String,
    /// `host:port` of the edge's WireGuard.
    pub endpoint: String,
    pub allowed_ips: Vec<String>,
    #[serde(default)]
    pub onion: Option<String>,
    #[serde(default)]
    pub onion_port: u16,
    pub socks_username: String,
    pub socks_password: String,
}

impl Enrolled {
    /// What the Tor gateway's losos-edge-chain reads (docs/schizo-mode.md,
    /// "Through an edge"), when the edge has an onion to reach it by.
    #[must_use]
    pub fn chain_file(&self) -> Option<serde_json::Value> {
        let onion = self.onion.as_deref()?;
        let (_, last) = onion.rsplit_once('.')?;
        if last != "onion" {
            return None;
        }
        Some(serde_json::json!({
            "onion": onion,
            "port": self.onion_port,
            "username": self.socks_username,
            "password": self.socks_password,
        }))
    }

    /// The endpoint's host and port, the host without brackets.
    #[must_use]
    pub fn endpoint_parts(&self) -> Option<(String, u16)> {
        let (host, port) = self.endpoint.rsplit_once(':')?;
        let host = host.trim_start_matches('[').trim_end_matches(']');
        Some((host.to_owned(), port.parse().ok()?)).filter(|(h, _)| !h.is_empty())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hands_the_gateway_its_file() {
        let mut e = Enrolled {
            address: "10.153.0.2/32".into(),
            server_public_key: "k".into(),
            endpoint: "[2001:db8::1]:51820".into(),
            allowed_ips: vec!["0.0.0.0/0".into()],
            onion: Some("abc.onion".into()),
            onion_port: 1080,
            socks_username: "alice".into(),
            socks_password: "pw".into(),
        };
        assert_eq!(e.endpoint_parts(), Some(("2001:db8::1".to_owned(), 51820)));
        let file = e.chain_file().unwrap();
        assert_eq!(file["onion"], "abc.onion");
        assert_eq!(file["port"], 1080);
        e.onion = Some("evil.example".into());
        assert!(e.chain_file().is_none());
    }
}
