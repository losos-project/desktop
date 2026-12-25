//! The rules and the table that take the host's traffic to the edge, and
//! nowhere while the tunnel is down.

use std::process::Command;

use losos_netd::edge::{DNS, LINK, PREF_EDGE, PREF_LOCAL, TABLE};

use super::View;
use crate::daemon::run_quiet;

pub(super) fn ip(args: &[&str]) -> bool {
    run_quiet("ip", args)
}

/// The host's traffic goes nowhere until the tunnel is back.
pub(super) fn route_nowhere() {
    ip(&["link", "del", LINK]);
    ip(&[
        "-4",
        "route",
        "replace",
        "unreachable",
        "default",
        "table",
        &TABLE.to_string(),
    ]);
}

/// The rules that send the host's traffic to the edge's table: its own
/// networks first, through the main table without its default route, then
/// everything else, and this machine's forwarder's servers, into the table.
/// sys-vpn's uplink takes the same way as the host (docs/vpn.md): with a
/// VPN set, its tunnel rides the edge's. The table starts out nowhere.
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
    ip(&[
        "-4",
        "route",
        "add",
        "unreachable",
        "default",
        "table",
        &table,
    ]);
    let local = PREF_LOCAL.to_string();
    let edge = PREF_EDGE.to_string();
    let from: Vec<&String> = std::iter::once(up).chain(&view.vpnext).collect();
    for link in &from {
        ip(&[
            "-4",
            "rule",
            "add",
            "pref",
            &local,
            "iif",
            link,
            "lookup",
            "main",
            "suppress_prefixlength",
            "0",
        ]);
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
