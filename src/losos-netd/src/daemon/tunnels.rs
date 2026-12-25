//! The daemon's half of the tunnels (`losos_netd::vpn`, `losos_netd::guard`):
//! what the host says is set, the firewall that holds connections to it, and
//! the VPN's rules and table. The edge's are `edge_run.rs`'s.

use std::io::ErrorKind;
use std::path::Path;

use losos_netd::guard::Guard;
use losos_netd::{nameservers, vpn};
use tracing::{info, warn};

use super::programs::{ip, ip_with, run_quiet};
use super::{State, Way};

/// The provider's servers while a VPN is set. Only a missing file means
/// none is: one that cannot be read still holds everything to the VPN.
pub(super) fn vpn_servers(host: &Path) -> Option<Vec<String>> {
    match std::fs::read_to_string(host.join("vpn")) {
        Ok(text) => Some(nameservers(&text)),
        Err(e) if e.kind() == ErrorKind::NotFound => None,
        Err(e) => {
            warn!(error = %e, "cannot read the VPN's servers");
            Some(Vec::new())
        }
    }
}

/// Whether an edge is set, by the same rule.
pub(super) fn edge_set(host: &Path) -> bool {
    host.join("edge").try_exists().unwrap_or(true)
}

impl State {
    /// Loads the firewall that holds connections to the tunnels. Before the
    /// mode's own rules, which let the host's connections out, and before
    /// the routing that follows: neither leaves a moment to go around them.
    pub(super) fn follow_guard(&mut self, guard: Guard) -> bool {
        if self.guard != Some(guard) {
            if !run_quiet("nft", &[&guard.ruleset(&self.config)]) {
                warn!(?guard, "cannot load the firewall for the tunnels");
                return false;
            }
            self.guard = Some(guard);
        }
        true
    }

    /// The VPN's rules and table (`losos_netd::vpn`), from `provider`, the
    /// provider's servers while one is set. Only once schizo mode is known,
    /// since it decides which link the rules take; until then the firewall
    /// forwards nothing from the host anyway. Rules are added before the
    /// old ones go, so a change never leaves a moment without them.
    pub(super) fn follow_vpn(&mut self, provider: Option<Vec<String>>) {
        if self.schizo.is_none() {
            return;
        }
        let schizo = self.schizo_on();
        let from = self
            .config
            .link(if schizo { "torext" } else { "up" })
            .map(|l| l.name.clone());
        let wanted = provider.and_then(|servers| {
            let dns = vpn::dns(&servers);
            let rules = vpn::rules(&from?, if schizo { &[] } else { &dns });
            Some((rules, dns))
        });
        if wanted.is_some() {
            if self.vpn.is_none() {
                ip_with(&[], &Guard::nowhere(vpn::TABLE));
            }
            self.route_vpn();
        }
        let old = self
            .vpn
            .as_ref()
            .map(|(r, _)| r.clone())
            .unwrap_or_default();
        let new = wanted.as_ref().map(|(r, _)| r.clone()).unwrap_or_default();
        if old == new {
            self.vpn = wanted;
            return;
        }
        for rule in new.iter().filter(|r| !old.contains(r)) {
            ip_with(&["-4", "rule", "add"], rule);
        }
        for rule in old.iter().filter(|r| !new.contains(r)) {
            ip_with(&["-4", "rule", "del"], rule);
        }
        if wanted.is_none() {
            ip(&["-4", "route", "flush", "table", &vpn::TABLE.to_string()]);
            self.vpn_way = Way::Nowhere;
        }
        let on = wanted.is_some();
        self.vpn = wanted;
        self.changed(format!("VPN {}", if on { "on" } else { "off" }));
    }

    /// Points the VPN's table at sys-vpn while its link is here. The kernel
    /// takes that route away with the link, which leaves nowhere.
    fn route_vpn(&mut self) {
        let table = vpn::TABLE.to_string();
        let link = self.config.link("vpn").map(|l| l.name.as_str());
        let routed = match (&self.config.vpn_gateway, link) {
            (Some(gateway), Some(link)) if self.links.contains_key(link) => ip(&[
                "-4", "route", "replace", "default", "via", gateway, "dev", link, "table", &table,
            ]),
            _ => false,
        };
        let way = Way::new(routed);
        if way != self.vpn_way {
            self.vpn_way = way;
            info!(routed, "VPN");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_missing_file_means_nothing_is_set() {
        let host = std::env::temp_dir().join(format!("losos-netd-host-{}", std::process::id()));
        std::fs::create_dir_all(&host).unwrap();
        assert_eq!(vpn_servers(&host), None);
        assert!(!edge_set(&host));
        // A directory in the file's place stands for a file no one can read.
        std::fs::create_dir_all(host.join("vpn")).unwrap();
        assert_eq!(vpn_servers(&host), Some(Vec::new()));
        std::fs::remove_dir(host.join("vpn")).unwrap();
        std::fs::write(host.join("vpn"), "nameserver 10.64.0.1\n").unwrap();
        std::fs::write(host.join("edge"), "id x\n").unwrap();
        assert_eq!(vpn_servers(&host), Some(vec!["10.64.0.1".to_owned()]));
        assert!(edge_set(&host));
        std::fs::remove_dir_all(&host).unwrap();
    }
}
