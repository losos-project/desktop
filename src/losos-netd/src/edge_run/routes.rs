//! The rules and the table that take the host's traffic to the edge, and
//! nowhere while the tunnel is down.

use std::process::Command;

use losos_netd::edge::{DNS, LINK, PREF_EDGE, PREF_LOCAL, TABLE};
use losos_netd::guard::Guard;
use losos_netd::own_range::OwnRange;

use super::View;
use crate::daemon::{ip_with, run_quiet};

pub(super) fn ip(args: &[&str]) -> bool {
    run_quiet("ip", args)
}

/// The host's traffic goes nowhere until the tunnel is back: what is left
/// of the table without the tunnel's route.
pub(super) fn route_nowhere() {
    ip(&["link", "del", LINK]);
}

/// The rules that send the host's traffic to the edge's table: the networks
/// this machine is on first, through the main table, then everything else,
/// and this machine's forwarder's servers, into the table. sys-vpn's uplink
/// takes the same way as the host (docs/vpn.md): with a VPN set, its tunnel
/// rides the edge's. The table starts out nowhere, and ends there.
pub(super) fn kill_switch(view: &View, schizo: bool) {
    if schizo {
        return;
    }
    let Some(up) = &view.up else { return };
    let table = TABLE.to_string();
    let rules_present = Command::new("ip")
        .args(["-4", "rule", "show", "pref", &PREF_EDGE.to_string()])
        .output()
        .map(|o| !o.stdout.is_empty())
        .unwrap_or(false);
    if rules_present {
        return;
    }
    ip_with(&[], &Guard::nowhere(TABLE));
    let edge = PREF_EDGE.to_string();
    let from: Vec<&String> = std::iter::once(up).chain(&view.vpnext).collect();
    for link in &from {
        for rule in OwnRange::rules(PREF_LOCAL, link) {
            ip_with(&["-4", "rule", "add"], &rule);
        }
    }
    for server in DNS {
        ip(&[
            "-4", "rule", "add", "pref", &edge, "to", server, "lookup", &table,
        ]);
    }
    for link in &from {
        ip(&[
            "-4", "rule", "add", "pref", &edge, "iif", link, "lookup", &table,
        ]);
    }
}

/// Everything of the edge's undone: the rules, the table and the tunnel.
pub fn teardown(_up: &Option<String>) {
    for pref in [PREF_LOCAL, PREF_EDGE] {
        let pref = pref.to_string();
        while ip(&["-4", "rule", "del", "pref", &pref]) {}
    }
    ip(&["-4", "route", "flush", "table", &TABLE.to_string()]);
    ip(&["link", "del", LINK]);
}
