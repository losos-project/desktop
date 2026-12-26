//! The edge the PC's traffic leaves through (docs/network-machine.md,
//! "Through an edge"): the pure half. The daemon's `edge` thread does the
//! browse, the probes, the enrolment and the routing around it.
//!
//! The edge is chosen by LosOS's own rule ([`losos_edge_path`]), the one a
//! box goes by: a gateway on the network first, else the edge the person
//! set. A gateway on the network is never the exit itself, though: only an
//! edge out on the internet may be, so through a gateway the exit is one of
//! the official edges it lists, the one the account's id weighs heaviest
//! on, as a box spreads over them. Whatever the exit, every address its URL
//! and its WireGuard endpoint resolve to must be public and off this
//! machine's own networks ([`exit_addresses_ok`]), so traffic meant for the
//! internet never ends at something on the person's LAN.

mod account;
mod address;
mod enrolled;

use losos_edge_path::{weight, EdgePath, Tier};
use serde::Serialize;

pub use account::Account;
pub use address::{exit_addresses_ok, public};
pub use enrolled::Enrolled;

/// The WireGuard interface to the exit.
pub const LINK: &str = "losos-edge";
/// The routing table the host's traffic takes while an edge is wanted:
/// the tunnel, or nowhere while it is down.
pub const TABLE: u32 = 153;
/// The rules' priorities, ahead of schizo mode's (152), which turns these
/// off before it turns its own on.
pub const PREF_LOCAL: u32 = 150;
pub const PREF_EDGE: u32 = 151;
/// Where the ad blocker's forwarder sends names while traffic leaves
/// through an edge, through the tunnel: Quad9, a Swiss foundation that
/// keeps no addresses. The networks' own servers would see every name, and
/// the edge drops traffic to private addresses anyway.
pub const DNS: [&str; 2] = ["9.9.9.9", "149.112.112.112"];
/// Tor's SOCKS on the gateway, which schizo mode reaches the edge through.
pub const TOR_SOCKS_PORT: u16 = 9050;

/// The exit for the path the rule chose. An edge out on the internet
/// (tertiary) is its own exit. Through a gateway (secondary) it is the
/// official edge out of `officials`, the gateway's list, that `seed` weighs
/// heaviest on; none when the gateway lists none.
#[must_use]
pub fn exit_url(path: &EdgePath, officials: &[String], seed: &str) -> Option<String> {
    match path.tier {
        Tier::Tertiary | Tier::Primary => Some(path.url.clone()),
        Tier::Secondary => officials
            .iter()
            .filter(|u| losos_edge_path::plain_http_url(u))
            .max_by_key(|u| weight(seed, u))
            .cloned(),
    }
}

/// Where things stand, as `losos-netd edge status` prints it for Settings
/// and `losos-edge status`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Status {
    /// `none` (no edge set), `searching`, `up`, or `blocked` (set, and the
    /// host's traffic goes nowhere until it is up).
    pub state: &'static str,
    /// The edge the rule chose and where it was found.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub edge: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tier: Option<&'static str>,
    /// The edge traffic leaves through.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exit: Option<String>,
    /// `wireguard`, or `onion` in schizo mode.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub via: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use losos_edge_path::Source;

    fn path(tier: Tier) -> EdgePath {
        EdgePath {
            name: "gate".into(),
            url: "http://192.168.1.7:8443".into(),
            source: Source::Lan,
            tunnel: "192.168.1.7:7843".into(),
            tier,
            cluster: None,
            member: None,
            official_cluster: None,
        }
    }

    #[test]
    fn a_gateway_is_never_the_exit() {
        let officials = vec![
            "https://a.edge.example".to_owned(),
            "https://b.edge.example".to_owned(),
        ];
        let through = exit_url(&path(Tier::Secondary), &officials, "alice").unwrap();
        assert!(officials.contains(&through));
        // The same account takes the same official edge every time.
        assert_eq!(
            exit_url(&path(Tier::Secondary), &officials, "alice").unwrap(),
            through
        );
        assert_eq!(exit_url(&path(Tier::Secondary), &[], "alice"), None);
        let mut out = path(Tier::Tertiary);
        out.url = "https://edge.example".into();
        assert_eq!(
            exit_url(&out, &officials, "alice").as_deref(),
            Some("https://edge.example")
        );
    }
}
