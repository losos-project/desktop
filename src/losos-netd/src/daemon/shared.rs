//! The daemon's state as its threads share it, the loop that looks at everything,
//! and what the mDNS and edge threads read from it.

use std::net::Ipv4Addr;
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use losos_netd::Config;

use super::link::Kind;
use super::State;

/// How often everything is looked at.
const TICK: Duration = Duration::from_secs(1);

pub struct Shared {
    pub(super) state: Mutex<State>,
    pub(super) changed: Condvar,
    /// The edge thread's answers (`edge_run.rs`).
    pub edge: crate::edge_run::Edge,
}

/// The daemon's loop: a look every second, or sooner when asked.
pub fn run_loop(shared: &Shared) {
    loop {
        {
            let mut state = shared.state.lock().unwrap();
            let before = state.generation;
            state.tick();
            if state.generation != before {
                shared.changed.notify_all();
            }
            let _ = shared.changed.wait_timeout(state, TICK);
        }
    }
}

impl Shared {
    /// The host's link and the cards with an address, for mDNS; neither in
    /// schizo mode or before the mode is known.
    pub fn mdns_links(&self) -> (Option<String>, Vec<(String, Ipv4Addr)>) {
        let state = self.state.lock().unwrap();
        if state.schizo != Some(false) {
            return (None, Vec::new());
        }
        let up = state.config.link("up").map(|l| l.name.clone());
        let cards = state
            .links
            .iter()
            .filter(|(_, l)| l.kind != Kind::Static)
            .filter_map(|(name, l)| Some((name.clone(), l.ipv4.as_deref()?.parse().ok()?)))
            .collect();
        (up, cards)
    }

    /// What the edge thread works from (`edge_run.rs`).
    pub fn edge_view(&self) -> crate::edge_run::View {
        let state = self.state.lock().unwrap();
        let state_dir = state.config.state_disk.as_ref().map_or_else(
            || PathBuf::from("/run/losos-netd"),
            |(_, path)| path.clone(),
        );
        crate::edge_run::View {
            known: state.schizo.is_some(),
            host: state.config.host.clone(),
            schizo: state.schizo_on(),
            gateway: state.config.gateway.clone(),
            up: state.config.link("up").map(|l| l.name.clone()),
            vpnext: state.config.link("vpnext").map(|l| l.name.clone()),
            cards: state
                .links
                .iter()
                .filter(|(_, l)| l.kind != Kind::Static)
                .filter_map(|(name, l)| Some((name.clone(), l.ipv4.as_deref()?.parse().ok()?)))
                .collect(),
            nets: crate::edge_run::own_networks(),
            state: state_dir,
        }
    }

    /// Whether the forwarder sends names through the edge's tunnel.
    pub fn set_edge_dns(&self, on: bool) {
        let mut state = self.state.lock().unwrap();
        if state.edge_dns != on {
            state.edge_dns = on;
            state.follow_host();
        }
    }
}

pub fn shared(config: Config) -> Arc<Shared> {
    Arc::new(Shared {
        state: Mutex::new(State::new(config)),
        changed: Condvar::new(),
        edge: crate::edge_run::Edge::default(),
    })
}

/// Stops everything the daemon started; the power button's last act.
pub(super) fn shutdown(shared: &Shared) {
    if let Ok(mut state) = shared.state.lock() {
        state.stop_all();
    }
}
