//! Schizo mode's firewall, rules and table, which take the host's traffic to the
//! Tor gateway or nowhere.

use losos_netd::guard::Guard;

use super::programs::{ip, ip_with, run_quiet};
use super::State;

impl State {
    /// The firewall and routing for schizo mode on or off; false when the
    /// firewall would not load. On does not wait for the gateway's link:
    /// until [`Self::route_schizo`] has it, the host's traffic goes nowhere.
    pub(super) fn apply_schizo(&mut self, on: bool) -> bool {
        let rules = if on {
            &self.config.nft_on
        } else {
            &self.config.nft_off
        };
        if let Some(rules) = rules {
            if !run_quiet("nft", &["-f", &rules.to_string_lossy()]) {
                return false;
            }
        }
        let table = self.config.schizo_table.to_string();
        let up = self.config.link("up").map(|l| l.name.clone());
        ip(&["-4", "rule", "del", "pref", &table]);
        if on {
            // The edge's rules come ahead of these and would send the
            // host's traffic around Tor; its thread sees the mode next and
            // keeps them off (the firewall drops that path meanwhile too).
            crate::edge_run::teardown(&up);
            ip_with(&[], &Guard::nowhere(self.config.schizo_table));
            if let Some(up) = up {
                ip(&[
                    "-4", "rule", "add", "pref", &table, "iif", &up, "lookup", &table,
                ]);
            }
        } else {
            ip(&["-4", "route", "flush", "table", &table]);
        }
        true
    }

    /// Points schizo mode's table at the gateway while its link is here.
    /// The kernel takes the route away with the link, which comes and goes
    /// while the mode stays on: the host plugs it in again whenever its own
    /// services start again.
    pub(super) fn route_schizo(&self) -> bool {
        let link = self.config.link("tor").map(|l| l.name.as_str());
        let table = self.config.schizo_table.to_string();
        match (&self.config.gateway, link) {
            (Some(gateway), Some(link)) if self.links.contains_key(link) => ip(&[
                "-4", "route", "replace", "default", "via", gateway, "dev", link, "table", &table,
            ]),
            _ => false,
        }
    }
}
