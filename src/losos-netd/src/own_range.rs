//! The networks the PC is on, which stay in reach around a VPN or an edge
//! (docs/vpn.md, docs/network-machine.md).
//!
//! A network names the range its lease is for, and the kernel routes that
//! range to the card. Any network can name any range, so its word is not
//! taken: only addresses nobody has on the internet are local.

/// A range of addresses a network may call its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OwnRange {
    Ten,
    OneSevenTwo,
    OneNineTwo,
    LinkLocal,
}

impl OwnRange {
    pub const ALL: [Self; 4] = [
        Self::Ten,
        Self::OneSevenTwo,
        Self::OneNineTwo,
        Self::LinkLocal,
    ];

    #[must_use]
    pub fn range(self) -> &'static str {
        match self {
            Self::Ten => "10.0.0.0/8",
            Self::OneSevenTwo => "172.16.0.0/12",
            Self::OneNineTwo => "192.168.0.0/16",
            Self::LinkLocal => "169.254.0.0/16",
        }
    }

    /// The `ip -4 rule add` arguments that let what comes in on `from`
    /// reach the networks this machine is on: these ranges through the main
    /// table, without its default route.
    #[must_use]
    pub fn rules(pref: u32, from: &str) -> Vec<Vec<String>> {
        let pref = pref.to_string();
        Self::ALL
            .map(|own| {
                [
                    "pref",
                    &pref,
                    "iif",
                    from,
                    "to",
                    own.range(),
                    "lookup",
                    "main",
                    "suppress_prefixlength",
                    "0",
                ]
                .map(str::to_owned)
                .to_vec()
            })
            .to_vec()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_public_address_is_never_local() {
        let rules = OwnRange::rules(148, "up0");
        assert_eq!(rules.len(), 4);
        for rule in rules {
            assert_eq!(rule[..5], ["pref", "148", "iif", "up0", "to"]);
            let (net, prefix) = rule[5].split_once('/').unwrap();
            let net: std::net::Ipv4Addr = net.parse().unwrap();
            let last = u32::from(net) | (u32::MAX >> prefix.parse::<u32>().unwrap());
            for address in [net, last.into()] {
                assert!(address.is_private() || address.is_link_local(), "{address}");
            }
        }
    }
}
