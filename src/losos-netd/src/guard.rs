//! The firewall that holds connections to the VPN or the edge while one is
//! set (docs/vpn.md, docs/network-machine.md), whatever the routing says:
//! by a card, only what is on the networks the PC is on ([`OwnRange`]).

use crate::own_range::OwnRange;
use crate::{edge, Config};

/// What the person has set, which decides the links the firewall holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Guard {
    pub vpn: bool,
    pub edge: bool,
    pub schizo: bool,
}

impl Guard {
    /// The `ip` arguments for a tunnel's table to end in nowhere. The
    /// tunnel's own route comes ahead of it, and when the tunnel's link goes
    /// the kernel takes only that one away: an empty table would send
    /// everything on to the next rule, and out through a card.
    #[must_use]
    pub fn nowhere(table: u32) -> Vec<String> {
        let table = table.to_string();
        [
            "-4",
            "route",
            "replace",
            "unreachable",
            "default",
            "metric",
            "4096",
            "table",
            &table,
        ]
        .map(str::to_owned)
        .to_vec()
    }

    /// The links whose connections only a tunnel may carry: the host's and
    /// Tor's with a VPN; the host's and sys-vpn's with an edge, whose tunnel
    /// schizo mode does without.
    fn held(self) -> Vec<&'static str> {
        let links = [
            ("up", self.vpn || self.edge),
            ("torext", self.vpn),
            ("vpnext", self.edge && !self.schizo),
        ];
        links
            .into_iter()
            .filter_map(|(role, held)| held.then_some(role))
            .collect()
    }

    /// The table, whole. It drops and never accepts, and comes before the
    /// tables network-machine.nix loads. What is meant for this machine's
    /// own links stays off the cards in every mode, or a network whose lease
    /// overlaps one would be handed the answers to the host.
    #[must_use]
    pub fn ruleset(self, config: &Config) -> String {
        let quoted = |names: Vec<&str>| {
            let names: Vec<String> = names.iter().map(|n| format!("\"{n}\"")).collect();
            names.join(", ")
        };
        let mut links = vec!["lo"];
        links.extend(config.links.iter().map(|l| l.name.as_str()));
        let links = quoted(links);
        let own = config
            .links
            .iter()
            .map(|l| format!("oifname != {{ {links} }} ip daddr {} drop\n", l.address))
            .collect::<Vec<_>>()
            .concat();
        // The host's own cards are behind `wan`, so it is a way out too.
        let mut ways = vec![edge::LINK];
        ways.extend(
            config
                .links
                .iter()
                .filter(|l| l.role != "wan")
                .map(|l| l.name.as_str()),
        );
        let ways = quoted(ways);
        let ranges = OwnRange::ALL.map(OwnRange::range).join(", ");
        let held = self
            .held()
            .into_iter()
            .filter_map(|role| config.link(role))
            .map(|l| {
                format!(
                    "iifname \"{}\" oifname != {{ {ways} }} ip daddr != {{ {ranges} }} drop\n",
                    l.name
                )
            })
            .collect::<Vec<_>>()
            .concat();
        format!(
            "table inet network-guard\n\
             delete table inet network-guard\n\
             table inet network-guard {{\n\
             chain forward {{\n\
             type filter hook forward priority filter - 1; policy accept;\n\
             {own}{held}}}\n\
             chain output {{\n\
             type filter hook output priority filter - 1; policy accept;\n\
             {own}}}\n\
             }}\n"
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config() -> Config {
        Config::parse(
            "link up 52:54:00:4c:1e:01 up0 10.139.0.1/24\n\
             link wan 52:54:00:4c:1e:02 wan0 10.139.1.2/24 10.139.1.1\n\
             link torext 52:54:00:4c:1e:04 torext0 10.152.192.1/24\n\
             link vpn 52:54:00:4c:1e:06 vpn0 10.154.0.11/24\n\
             link vpnext 52:54:00:4c:1e:07 vpnext0 10.154.1.1/24\n",
        )
        .unwrap()
    }

    /// The links a ruleset holds to the tunnels.
    fn held(vpn: bool, edge: bool, schizo: bool) -> Vec<String> {
        let guard = Guard { vpn, edge, schizo };
        guard
            .ruleset(&config())
            .lines()
            .filter_map(|l| l.strip_prefix("iifname \"")?.split('"').next())
            .map(str::to_owned)
            .collect()
    }

    #[test]
    fn holds_what_the_tunnels_carry() {
        assert_eq!(held(false, false, false), [""; 0]);
        assert_eq!(held(true, false, false), ["up0", "torext0"]);
        assert_eq!(held(false, true, false), ["up0", "vpnext0"]);
        // Schizo mode has no tunnel to the edge: the VPN's leaves without.
        assert_eq!(held(true, true, true), ["up0", "torext0"]);
    }

    #[test]
    fn the_hosts_cards_are_a_way_out_and_its_link_is_not() {
        let text = Guard {
            vpn: true,
            edge: false,
            schizo: false,
        }
        .ruleset(&config());
        let rule = text.lines().find(|l| l.starts_with("iifname")).unwrap();
        assert!(!rule.contains("wan0"), "{rule}");
        assert!(rule.contains("\"losos-edge\", \"up0\""), "{rule}");
        // In both chains, and past every link including wan0.
        let own = "oifname != { \"lo\", \"up0\", \"wan0\", \"torext0\", \"vpn0\", \"vpnext0\" } \
                   ip daddr 10.139.0.1/24 drop";
        assert_eq!(text.lines().filter(|l| *l == own).count(), 2, "{text}");
    }
}
