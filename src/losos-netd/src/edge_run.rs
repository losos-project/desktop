//! The daemon's edge thread (docs/network-machine.md, "Through an
//! edge"; the pure half is losos_netd::edge): while the person has set an
//! edge, it looks for one the way a LosOS box does, enrols this machine at
//! the exit, and sends the host's traffic there.
//!
//! Outside schizo mode the exit is a WireGuard tunnel. The host's traffic
//! takes a routing table of its own whose only way out is the tunnel, so
//! while it is down nothing the host sends leaves at all, the way a VPN's
//! kill switch works; the person's own networks stay in reach. In schizo
//! mode the tunnel is down and the rules gone, and the enrolment's onion
//! address and SOCKS account go to the host, which hands them to the Tor
//! gateway: Tor carries the connection to the edge, and the edge makes it.
//! Everything this thread asks the edges then goes through Tor too.

mod answers;
mod ask;
mod browse;
mod look;
mod routes;
mod tunnel;
mod view;

use std::sync::Arc;
use std::time::{Duration, Instant};

use losos_netd::edge::{Account, Enrolled, Status};
use tracing::{info, warn};

use crate::daemon::Shared;

pub use answers::Edge;
use look::look;
pub use routes::teardown;
use routes::{kill_switch, route_nowhere};
use tunnel::handshake_fresh;
pub use view::{own_networks, View};

/// A new look while the exit is up, and while it is not.
const LOOK_UP: Duration = Duration::from_secs(300);
const LOOK_DOWN: Duration = Duration::from_secs(20);

/// What this thread knows between looks.
#[derive(Default)]
struct Current {
    /// The rule's last path, which it keeps while that edge answers.
    path: Option<String>,
    exit: Option<String>,
    enrolled: Option<Enrolled>,
    /// The tunnel is configured for `enrolled`.
    up: bool,
    schizo: Option<bool>,
    next: Option<Instant>,
}

pub fn run(shared: Arc<Shared>, edge: Arc<Edge>) {
    let mut current = Current::default();
    loop {
        pass(&shared, &edge, &mut current);
        std::thread::sleep(Duration::from_secs(2));
    }
}

fn pass(shared: &Shared, edge: &Edge, current: &mut Current) {
    let view = shared.edge_view();
    // Not before the mode is known: in schizo mode even this machine's own
    // enrolment must not leave around Tor.
    if !view.known {
        return;
    }
    let account = view
        .host
        .as_ref()
        .and_then(|h| std::fs::read_to_string(h.join("edge")).ok())
        .map(|t| Account::parse(&t));
    let account = match account {
        None => {
            if edge.status.lock().unwrap().state == "none" {
                return;
            }
            info!("no edge set");
            teardown(&view.up);
            shared.set_edge_dns(false);
            *edge.chain.lock().unwrap() = None;
            *current = Current::default();
            edge.set(Status {
                state: "none",
                ..Status::default()
            });
            return;
        }
        Some(Err(e)) => {
            kill_switch(&view, view.schizo);
            shared.set_edge_dns(false);
            edge.set(blocked(format!("the edge setting: {e}")));
            return;
        }
        Some(Ok(a)) => a,
    };

    // The mode changed: what was set up belongs to the other one.
    if current.schizo != Some(view.schizo) {
        teardown(&view.up);
        *edge.chain.lock().unwrap() = None;
        *current = Current {
            schizo: Some(view.schizo),
            ..Current::default()
        };
    }
    if view.schizo {
        // The gateway's link carries everything; the tunnel would be a way
        // around Tor.
        shared.set_edge_dns(false);
    } else {
        kill_switch(&view, false);
        if current.up && !handshake_fresh() {
            warn!("the tunnel to the edge has had no handshake for minutes");
            current.up = false;
            current.next = None;
            route_nowhere();
        }
    }
    if current.next.is_some_and(|t| Instant::now() < t) {
        return;
    }
    let look = look(&view, &account, current);
    let up = look.is_ok();
    // Names go through the tunnel once it is up. Until then the forwarder
    // keeps the network's servers, which is how this machine finds the
    // edge at all; the host's traffic goes nowhere meanwhile.
    shared.set_edge_dns(up && !view.schizo);
    current.next = Some(Instant::now() + if up { LOOK_UP } else { LOOK_DOWN });
    match look {
        Ok(status) => edge.set(status),
        Err(status) => {
            if !view.schizo {
                route_nowhere();
                current.up = false;
            }
            edge.set(*status)
        }
    }
    // The gateway keeps the enrolment it has while a look fails: its chain
    // refuses what the edge does not take, and never falls back to Tor's
    // exits.
    if view.schizo {
        *edge.chain.lock().unwrap() = current.enrolled.as_ref().and_then(Enrolled::chain_file);
    }
}

fn blocked(reason: String) -> Status {
    Status {
        state: "blocked",
        reason: Some(reason),
        ..Status::default()
    }
}
