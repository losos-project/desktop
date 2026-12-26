//! Writing the file again: as the host keeps it, and as `wg` takes it.

use std::fmt::Write as _;
use std::net::Ipv4Addr;

use super::Tunnel;

impl Tunnel {
    /// The file again, in the same form, with only what was taken: what the
    /// host keeps and hands to sys-vpn.
    #[must_use]
    pub fn render(&self) -> String {
        let mut out = String::from("[Interface]\n");
        let _ = writeln!(out, "PrivateKey = {}", self.private_key);
        let addresses: Vec<String> = self
            .addresses
            .iter()
            .map(|(a, p)| format!("{a}/{p}"))
            .collect();
        let _ = writeln!(out, "Address = {}", addresses.join(", "));
        if !self.dns.is_empty() {
            let dns: Vec<String> = self.dns.iter().map(ToString::to_string).collect();
            let _ = writeln!(out, "DNS = {}", dns.join(", "));
        }
        if let Some(mtu) = self.mtu {
            let _ = writeln!(out, "MTU = {mtu}");
        }
        out.push_str("\n[Peer]\n");
        let _ = writeln!(out, "PublicKey = {}", self.peer.public_key);
        if let Some(psk) = &self.peer.preshared_key {
            let _ = writeln!(out, "PresharedKey = {psk}");
        }
        let _ = writeln!(out, "Endpoint = {}", self.peer.endpoint());
        out.push_str("AllowedIPs = 0.0.0.0/0\n");
        if let Some(k) = self.peer.keepalive {
            let _ = writeln!(out, "PersistentKeepalive = {k}");
        }
        out
    }

    /// What `wg setconf` takes for the tunnel, with the endpoint at the
    /// address sys-vpn resolved and its packets carrying `fwmark`, which is
    /// how they leave by the uplink rather than into the tunnel.
    #[must_use]
    pub fn wg_config(&self, endpoint: Ipv4Addr, fwmark: u32) -> String {
        let mut out = String::from("[Interface]\n");
        let _ = writeln!(out, "PrivateKey = {}", self.private_key);
        let _ = writeln!(out, "FwMark = {fwmark}");
        out.push_str("\n[Peer]\n");
        let _ = writeln!(out, "PublicKey = {}", self.peer.public_key);
        if let Some(psk) = &self.peer.preshared_key {
            let _ = writeln!(out, "PresharedKey = {psk}");
        }
        let _ = writeln!(out, "Endpoint = {endpoint}:{}", self.peer.port);
        out.push_str("AllowedIPs = 0.0.0.0/0\n");
        // Always a keepalive: the uplink's NAT would forget an idle tunnel.
        let _ = writeln!(
            out,
            "PersistentKeepalive = {}",
            self.peer.keepalive.unwrap_or(25)
        );
        out
    }
}
