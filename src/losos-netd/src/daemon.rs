//! The daemon: the network cards, their addresses and Wi-Fi, the routing
//! and firewall, the programs the machine keeps running, and the answers to
//! nmcli. One thread looks at everything once a second and acts; the
//! control socket's connections ask it questions under the same lock.

mod answers;
mod cards;
mod control;
mod dhcp;
mod files;
mod host;
mod link;
mod power;
mod programs;
mod schizo;
mod shared;
mod tunnels;
mod wifi;

use std::collections::BTreeMap;
use std::process::Child;
use std::time::Instant;

use losos_netd::guard::Guard;
use losos_netd::nmcli::Key;
use losos_netd::saved::{self, Saved};
use losos_netd::Config;
use tracing::info;

pub use control::{read_lines, serve};
pub use dhcp::dhcp_hook;
use files::state_dir;
pub use files::{import, prepare};
use link::{Kind, Link};
pub use power::power_button;
use programs::stop;
pub use programs::{ip_with, run_quiet};
use shared::shutdown;
pub use shared::{run_loop, shared, Shared};

/// Where a routing table of a tunnel's leads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Way {
    Nowhere,
    Gateway,
}

impl Way {
    /// The gateway while there is a route to it.
    fn new(routed: bool) -> Self {
        if routed {
            Self::Gateway
        } else {
            Self::Nowhere
        }
    }
}

pub struct State {
    config: Config,
    links: BTreeMap<String, Link>,
    saved: Vec<Saved>,
    /// Networks added with `save no`: here until the machine restarts.
    unsaved: Vec<Saved>,
    failed: BTreeMap<String, Instant>,
    radio: bool,
    schizo: Option<bool>,
    /// Where schizo mode's table leads: the Tor gateway.
    tor: Way,
    /// The edge's tunnel is up (`edge_run.rs`): names go through it too.
    edge_dns: bool,
    /// The VPN's rules as applied: the link they take and the servers
    /// they send into sys-vpn (`losos_netd::vpn`), and the provider's
    /// servers the forwarder asks. None while no VPN is set.
    vpn: Option<(Vec<Vec<String>>, Vec<String>)>,
    /// Where the VPN's table leads: sys-vpn.
    vpn_way: Way,
    /// What the firewall holds to the tunnels, once it is loaded.
    guard: Option<Guard>,
    upstreams: String,
    running: Vec<(Vec<String>, Option<Child>, Instant)>,
    /// Bumped on every change `nmcli monitor` would print.
    generation: u64,
    changes: Vec<String>,
}

impl State {
    pub fn new(config: Config) -> Self {
        let saved = saved::load(&state_dir(&config));
        Self {
            running: config
                .run
                .iter()
                .map(|c| (c.clone(), None, Instant::now()))
                .collect(),
            config,
            links: BTreeMap::new(),
            saved,
            unsaved: Vec::new(),
            failed: BTreeMap::new(),
            radio: true,
            schizo: None,
            tor: Way::Nowhere,
            vpn: None,
            vpn_way: Way::Nowhere,
            guard: None,
            edge_dns: false,
            upstreams: String::new(),
            generation: 0,
            changes: Vec::new(),
        }
    }

    fn changed(&mut self, what: String) {
        info!("{what}");
        self.generation += 1;
        self.changes.push(what);
        if self.changes.len() > 64 {
            self.changes.remove(0);
        }
    }

    fn all_saved(&self) -> impl Iterator<Item = &Saved> {
        self.saved.iter().chain(self.unsaved.iter())
    }

    fn find(&self, key: &Key) -> Option<Saved> {
        self.all_saved()
            .find(|s| match key {
                Key::Uuid(u) => &s.uuid == u,
                Key::Id(id) => &s.name == id || &s.uuid == id,
            })
            .cloned()
    }

    fn schizo_on(&self) -> bool {
        self.schizo == Some(true)
    }

    pub fn tick(&mut self) {
        self.discover();
        self.read_leases();
        // Before the cards: in schizo mode none joins a network with its
        // own MAC address, not even as this machine starts.
        self.follow_host();
        let names: Vec<(String, Kind)> = self
            .links
            .iter()
            .map(|(n, l)| (n.clone(), l.kind))
            .collect();
        for (name, kind) in names {
            match kind {
                Kind::Ethernet => self.ethernet(&name),
                Kind::Wifi => self.wifi(&name),
                Kind::Static => {}
            }
        }
        self.supervise();
    }

    pub fn stop_all(&mut self) {
        for link in self.links.values_mut() {
            stop(&mut link.dhcp);
            stop(&mut link.wpa);
        }
        for (_, child, _) in &mut self.running {
            stop(child);
        }
    }
}
