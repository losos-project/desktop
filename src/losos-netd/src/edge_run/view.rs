//! What the edge thread works from: the daemon's view of the machine.

use std::path::PathBuf;

use losos_edge_path::{parse_if_inet6, parse_proc_route, Net};

/// What the daemon tells this thread on each pass.
pub struct View {
    /// The daemon has applied schizo mode on or off.
    pub known: bool,
    pub host: Option<PathBuf>,
    pub schizo: bool,
    pub gateway: Option<String>,
    pub up: Option<String>,
    /// sys-vpn's uplink, whose tunnel leaves through the edge too.
    pub vpnext: Option<String>,
    /// The cards with an address, by name.
    pub cards: Vec<(String, std::net::Ipv4Addr)>,
    /// The networks this machine is on.
    pub nets: Vec<Net>,
    /// Where the WireGuard key is kept.
    pub state: PathBuf,
}

/// The networks this machine is on, from the kernel.
pub fn own_networks() -> Vec<Net> {
    let mut nets = std::fs::read_to_string("/proc/net/route")
        .map(|t| parse_proc_route(&t))
        .unwrap_or_default();
    nets.extend(
        std::fs::read_to_string("/proc/net/if_inet6")
            .map(|t| parse_if_inet6(&t))
            .unwrap_or_default(),
    );
    nets
}
