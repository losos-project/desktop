//! What the host asks for: schizo mode, and where the forwarder sends names.

use std::path::Path;

use losos_netd::guard::Guard;
use losos_netd::nameservers;
use tracing::info;

use super::dhcp::DHCP_DIR;
use super::files::read;
use super::link::Kind;
use super::{tunnels, State, Way};

/// The forwarder's servers (losos-adblock serve's override).
const UPSTREAMS: &str = "/run/losos-adblock/upstreams";
/// There while those servers must be the only ones asked: the gateway in
/// schizo mode, or the resolvers through the edge's tunnel. The forwarder's
/// encrypted servers stand aside meanwhile.
const FORCED: &str = "/run/losos-adblock/upstreams-forced";

impl State {
    /// Follows the host: schizo mode, and where the forwarder sends names.
    pub(super) fn follow_host(&mut self) {
        let host = self.config.host.clone();
        let schizo = host.as_ref().is_some_and(|h| h.join("schizo").exists());
        let vpn = host.as_deref().and_then(tunnels::vpn_servers);
        let guarded = self.follow_guard(Guard {
            vpn: vpn.is_some(),
            edge: host.as_deref().is_some_and(tunnels::edge_set),
            schizo,
        });
        if self.schizo != Some(schizo) && guarded {
            // Neither mode while it is half applied, so going back is applied too.
            self.schizo = self.apply_schizo(schizo).then_some(schizo);
            if self.schizo.is_some() {
                self.changed(format!("schizo mode {}", if schizo { "on" } else { "off" }));
            }
        }
        self.tor = Way::new(schizo && self.route_schizo());
        self.follow_vpn(vpn);
        let host_upstreams = host
            .as_ref()
            .and_then(|h| read(h.join("upstreams")))
            .map(|t| nameservers(&t))
            .unwrap_or_default();
        let servers: Vec<String> = if schizo {
            self.config.gateway.iter().cloned().collect()
        } else if let Some((_, dns)) = &self.vpn {
            dns.clone()
        } else if self.edge_dns {
            losos_netd::edge::DNS
                .iter()
                .map(|s| (*s).to_owned())
                .collect()
        } else if !host_upstreams.is_empty() {
            host_upstreams
        } else {
            let mut all = Vec::new();
            for (name, link) in &self.links {
                if link.kind == Kind::Static || link.ipv4.is_none() {
                    continue;
                }
                if let Some(lease) = read(Path::new(DHCP_DIR).join(name)) {
                    for line in lease.lines() {
                        if let Some(dns) = line.strip_prefix("dns=") {
                            all.extend(dns.split_whitespace().map(str::to_owned));
                        }
                    }
                }
            }
            all
        };
        let text: String = servers
            .iter()
            .flat_map(|s| ["nameserver ", s, "\n"])
            .collect();
        if text != self.upstreams {
            let _ = std::fs::create_dir_all("/run/losos-adblock");
            let partial = format!("{UPSTREAMS}.new");
            if std::fs::write(&partial, &text)
                .and_then(|()| std::fs::rename(&partial, UPSTREAMS))
                .is_ok()
            {
                self.upstreams = text;
                info!(?servers, "DNS servers");
            }
        }
        let forced = schizo || self.vpn.is_some() || self.edge_dns;
        if forced != Path::new(FORCED).exists() {
            let _ = if forced {
                std::fs::write(FORCED, "")
            } else {
                std::fs::remove_file(FORCED)
            };
        }
    }
}
